// The program that runs a language model (docs/adr/0007-local-translation.md). It reads what to write from a file, with one JSON object
// by line, and answers with one JSON object by line. It opens no connection and writes no file.
#include "ggml-backend.h"
#include "llama.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

#ifdef _WIN32
#define NOMINMAX
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#endif

using json = nlohmann::json;

static void put(const json &line) {
    // What a model writes can end in half of a letter. It is replaced, and never breaks the answer.
    const std::string text = line.dump(-1, ' ', false, json::error_handler_t::replace) + "\n";
    std::fwrite(text.data(), 1, text.size(), stdout);
    // The app was killed: nobody listens, and going on would only heat the computer.
    if (std::fflush(stdout) != 0) std::_Exit(3);
}

static int fail(const char *code) {
    put({{"kind", "problem"}, {"code", code}});
    return 1;
}

struct Freed {
    void operator()(llama_model *model) const { llama_model_free(model); }
    void operator()(llama_context *context) const { llama_free(context); }
    void operator()(llama_sampler *sampler) const { llama_sampler_free(sampler); }
};

class Writer {
  public:
    std::unique_ptr<llama_model, Freed> model;
    std::unique_ptr<llama_context, Freed> context;
    const llama_vocab *words = nullptr;
    int size = 0, batch = 512;
    /// What the memory of the model holds, so the start that two requests share is read once.
    std::vector<llama_token> held;
    /// The last answer that was made of numbered lines.
    std::string last;

    /// The last lines of the answer before, numbered from one, so a translation goes on as it was.
    std::string carried(int count) const {
        std::vector<std::string> lines;
        std::istringstream in(last);
        for (std::string line; std::getline(in, line);) {
            const size_t bar = line.find('|');
            if (bar != std::string::npos) lines.push_back(line.substr(bar + 1));
        }
        std::string out;
        if (int(lines.size()) < count) return out;
        for (int i = 0; i < count; i++) out += std::to_string(i + 1) + "|" + lines[lines.size() - size_t(count - i)] + "\n";
        return out;
    }

    std::vector<llama_token> tokens(const std::string &text, bool start, bool special) const {
        std::vector<llama_token> out(text.size() + 8);
        const int count = llama_tokenize(words, text.data(), int(text.size()), out.data(), int(out.size()), start, special);
        out.resize(size_t(std::max(count, 0)));
        return out;
    }

    std::string piece(llama_token token) const {
        char small[256];
        const int count = llama_token_to_piece(words, token, small, sizeof small, 0, false);
        return count > 0 ? std::string(small, size_t(count)) : std::string();
    }

    void forget() {
        llama_memory_clear(llama_get_memory(context.get()), true);
        held.clear();
    }

    bool read(std::vector<llama_token> list) {
        for (size_t at = 0; at < list.size(); at += size_t(batch)) {
            const int count = int(std::min(list.size() - at, size_t(batch)));
            if (llama_decode(context.get(), llama_batch_get_one(list.data() + at, count)) != 0) return false;
        }
        return true;
    }

    /// Puts the model right after this text, reading only what is not there yet.
    bool place(const std::vector<llama_token> &list) {
        size_t same = 0;
        while (same < held.size() && same + 1 < list.size() && held[same] == list[same]) same++;
        // Some models cannot go back. They start again.
        if (same < held.size() && !llama_memory_seq_rm(llama_get_memory(context.get()), 0, llama_pos(same), -1)) {
            forget();
            same = 0;
        }
        held.assign(list.begin(), list.end());
        if (read(std::vector<llama_token>(list.begin() + long(same), list.end()))) return true;
        forget();
        return false;
    }

    /// Writes until the model is done, the limit is reached or the space ends.
    json write(const json &ask, int used, bool live) {
        const int most = std::min(ask.value("most", 512), size - used - 1);
        const float heat = ask.value("temperature", 0.0f);
        std::unique_ptr<llama_sampler, Freed> chain(llama_sampler_chain_init(llama_sampler_chain_default_params()));
        const std::string grammar = ask.value("grammar", "");
        if (!grammar.empty()) {
            llama_sampler *rules = llama_sampler_init_grammar(words, grammar.c_str(), "root");
            if (!rules) return {{"kind", "end"}, {"reason", "grammar"}, {"text", ""}};
            llama_sampler_chain_add(chain.get(), rules);
        }
        if (heat > 0) {
            llama_sampler_chain_add(chain.get(), llama_sampler_init_top_k(20));
            llama_sampler_chain_add(chain.get(), llama_sampler_init_top_p(0.6f, 1));
            llama_sampler_chain_add(chain.get(), llama_sampler_init_temp(heat));
            llama_sampler_chain_add(chain.get(), llama_sampler_init_dist(ask.value("seed", 1u)));
        } else {
            llama_sampler_chain_add(chain.get(), llama_sampler_init_greedy());
        }
        std::string text, waiting;
        const char *reason = "length";
        int count = 0;
        for (; count < most; count++) {
            llama_token token = llama_sampler_sample(chain.get(), context.get(), -1);
            if (llama_vocab_is_eog(words, token)) {
                reason = "stop";
                break;
            }
            const std::string next = piece(token);
            text += next;
            if (live) {
                waiting += next;
                // Only whole letters: the last one can still be arriving.
                size_t end = waiting.size();
                while (end > 0 && (waiting[end - 1] & 0xC0) == 0x80) end--;
                if (end > 0 && (waiting[end - 1] & 0x80)) {
                    const unsigned char first = (unsigned char)waiting[end - 1];
                    const size_t need = first >= 0xF0 ? 4 : first >= 0xE0 ? 3 : 2;
                    end = waiting.size() - (end - 1) >= need ? waiting.size() : end - 1;
                } else {
                    end = waiting.size();
                }
                if (end > 0) put({{"kind", "piece"}, {"id", ask.at("id")}, {"text", waiting.substr(0, end)}});
                waiting.erase(0, end);
            }
            held.push_back(token);
            if (llama_decode(context.get(), llama_batch_get_one(&token, 1)) != 0) {
                forget();
                reason = "memory";
                break;
            }
        }
        return {{"kind", "end"}, {"reason", reason}, {"text", text}, {"tokens", count}};
    }

    json answer(const json &ask) {
        const std::string kind = ask.at("kind");
        const bool live = ask.value("live", false);
        if (kind == "translate") {
            // An encoder reads the whole text, and a decoder writes it in the other language.
            auto list = tokens(ask.at("text"), true, true);
            if (list.empty() || int(list.size()) > std::min(size, batch)) return {{"kind", "end"}, {"reason", "space"}, {"text", ""}};
            forget();
            if (llama_encode(context.get(), llama_batch_get_one(list.data(), int(list.size()))) != 0)
                return {{"kind", "end"}, {"reason", "memory"}, {"text", ""}};
            llama_token start = llama_model_decoder_start_token(model.get());
            if (start == LLAMA_TOKEN_NULL) start = llama_vocab_bos(words);
            if (!read({start})) return {{"kind", "end"}, {"reason", "memory"}, {"text", ""}};
            return write(ask, 1, live);
        }
        if (kind == "embed") {
            auto list = tokens(ask.at("text"), true, false);
            if (list.empty()) return {{"kind", "end"}, {"reason", "space"}, {"text", ""}};
            if (int(list.size()) > batch) list.resize(size_t(batch));
            forget();
            llama_batch one = llama_batch_init(int(list.size()), 0, 1);
            for (size_t i = 0; i < list.size(); i++) {
                one.token[i] = list[i];
                one.pos[i] = llama_pos(i);
                one.n_seq_id[i] = 1;
                one.seq_id[i][0] = 0;
                one.logits[i] = 1;
            }
            one.n_tokens = int(list.size());
            const int done = llama_model_has_encoder(model.get()) && !llama_model_has_decoder(model.get())
                                 ? llama_encode(context.get(), one)
                                 : llama_decode(context.get(), one);
            llama_batch_free(one);
            const float *numbers = done == 0 ? llama_get_embeddings_seq(context.get(), 0) : nullptr;
            if (!numbers) return {{"kind", "end"}, {"reason", "memory"}, {"text", ""}};
            const int count = llama_model_n_embd_out(model.get());
            double sum = 0;
            for (int i = 0; i < count; i++) sum += double(numbers[i]) * numbers[i];
            const double length = std::max(std::sqrt(sum), 1e-9);
            json list_out = json::array();
            // Four digits are more than what tells two texts apart.
            for (int i = 0; i < count; i++) list_out.push_back(std::round(numbers[i] / length * 1e4) / 1e4);
            return {{"kind", "end"}, {"reason", "stop"}, {"vector", list_out}};
        }
        std::vector<llama_token> list;
        // Only the frame of the conversation can give orders to the model. What a person said is always plain text, even when it
        // has the marks of the frame.
        for (const auto &part : ask.at("parts")) {
            const auto more = tokens(part.at(0), list.empty(), part.at(1).get<int>() != 0);
            list.insert(list.end(), more.begin(), more.end());
        }
        if (const int carry = ask.value("carry", 0); carry > 0) {
            const auto more = tokens(carried(carry), false, false);
            list.insert(list.end(), more.begin(), more.end());
        }
        if (list.empty() || int(list.size()) + 8 > size) return {{"kind", "end"}, {"reason", "space"}, {"text", ""}};
        if (!place(list)) return {{"kind", "end"}, {"reason", "memory"}, {"text", ""}};
        json done = write(ask, int(list.size()), live);
        last = done.at("text");
        return done;
    }
};

/// The video cards this program can use, one by line.
static int devices() {
    for (size_t i = 0; i < ggml_backend_dev_count(); i++) {
        ggml_backend_dev_t device = ggml_backend_dev_get(i);
        const auto type = ggml_backend_dev_type(device);
        if (type != GGML_BACKEND_DEVICE_TYPE_GPU && type != GGML_BACKEND_DEVICE_TYPE_IGPU) continue;
        size_t free = 0, total = 0;
        ggml_backend_dev_memory(device, &free, &total);
        put({{"kind", "device"}, {"name", ggml_backend_dev_description(device)}, {"memory", total}});
    }
    put({{"kind", "over"}});
    return 0;
}

static int run(const std::vector<std::string> &list) {
    if (list.size() == 2 && list[1] == "--devices") return devices();
    std::string file, asks;
    int threads = 4, size = 4096;
    bool gpu = false, vectors = false;
    for (size_t i = 1; i < list.size(); i++) {
        if (list[i] == "--gpu") gpu = true;
        else if (list[i] == "--vectors") vectors = true;
        else if (i + 1 >= list.size()) return fail("arguments");
        else if (list[i] == "--model") file = list[++i];
        else if (list[i] == "--asks") asks = list[++i];
        else if (list[i] == "--threads") threads = std::atoi(list[++i].c_str());
        else if (list[i] == "--context") size = std::atoi(list[++i].c_str());
        else return fail("arguments");
    }
    if (file.empty() || asks.empty() || threads < 1 || threads > 64 || size < 256 || size > 131072) return fail("arguments");

    Writer writer;
    llama_model_params how = llama_model_default_params();
    how.n_gpu_layers = gpu ? 999 : 0;
    writer.model.reset(llama_model_load_from_file(file.c_str(), how));
    if (!writer.model) return fail("model");
    writer.words = llama_model_get_vocab(writer.model.get());
    llama_context_params room = llama_context_default_params();
    const int trained = llama_model_n_ctx_train(writer.model.get());
    writer.size = trained > 0 ? std::min(size, trained) : size;
    // A text that is read whole, to translate or to find its meaning, has to fit in one go.
    const bool whole = vectors || llama_model_has_encoder(writer.model.get());
    writer.batch = whole ? writer.size : 512;
    room.n_ctx = uint32_t(writer.size);
    room.n_batch = room.n_ubatch = uint32_t(writer.batch);
    room.n_threads = room.n_threads_batch = threads;
    room.embeddings = vectors;
    room.offload_kqv = gpu;
    room.op_offload = gpu;
    writer.context.reset(llama_init_from_model(writer.model.get(), room));
    if (!writer.context) return fail("memory");
    put({{"kind", "ready"}});

    // With a dash, the requests come one by one by the standard input, for what is translated while someone speaks.
    std::ifstream file_in;
    if (asks != "-") {
        file_in.open(std::filesystem::u8path(asks));
        if (!file_in) return fail("asks");
    }
    std::istream &in = asks == "-" ? std::cin : file_in;
    for (std::string line; std::getline(in, line);) {
        if (line.empty()) continue;
        const json ask = json::parse(line, nullptr, false);
        if (ask.is_discarded()) return fail("asks");
        json answer = writer.answer(ask);
        answer["id"] = ask.at("id");
        put(answer);
    }
    put({{"kind", "over"}});
    return 0;
}

int main(int count, char **values) {
    std::vector<std::string> list(values, values + count);
#ifdef _WIN32
    // The arguments of main lose the accents, so they are taken again from the system.
    _setmode(_fileno(stdout), _O_BINARY);
    int wide_count = 0;
    wchar_t **wide = CommandLineToArgvW(GetCommandLineW(), &wide_count);
    list.clear();
    for (int i = 0; i < wide_count; i++) {
        const int size = WideCharToMultiByte(CP_UTF8, 0, wide[i], -1, nullptr, 0, nullptr, nullptr);
        std::string text(size_t(size), '\0');
        WideCharToMultiByte(CP_UTF8, 0, wide[i], -1, text.data(), size, nullptr, nullptr);
        text.resize(size_t(size) - 1);
        list.push_back(text);
    }
#ifdef CUEBROOK_VULKAN
    // A computer without a driver for it. The app goes on with the processor.
    if (!LoadLibraryW(L"vulkan-1.dll")) return 3;
#endif
#endif
    // Only what went wrong. The rest is for who develops the library.
    llama_log_set([](ggml_log_level level, const char *text, void *) {
        if (level == GGML_LOG_LEVEL_ERROR) std::fputs(text, stderr);
    }, nullptr);
    try {
        llama_backend_init();
        const int answer = run(list);
        std::fflush(stdout);
        // Leaving at once: closing a driver can crash after everything was said.
        std::_Exit(answer);
    } catch (const std::bad_alloc &) {
        return fail("memory");
    } catch (const std::exception &) {
        return fail("asks");
    }
}
