// The program that runs a Whisper model (docs/adr/0006-engine-process.md). It takes everything by arguments, reads raw sound from a
// file (16 kHz, one channel, 16 bits) and answers with one JSON object by line. It opens no connection and writes no file.
#include "ggml-backend.h"
#include "whisper.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <new>
#include <string>
#include <vector>

#ifdef _WIN32
// Without this, the names min and max of the system hide the ones of C++.
#define NOMINMAX
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#endif

static void put(const std::string &line) {
    std::fwrite(line.data(), 1, line.size(), stdout);
    std::fputc('\n', stdout);
    // The app was killed: nobody listens, and going on would only heat the computer.
    if (std::fflush(stdout) != 0) std::_Exit(3);
}

static std::string quoted(const std::string &text) {
    std::string out = "\"";
    for (unsigned char c : text) {
        if (c == '"' || c == '\\') {
            out += '\\';
            out += char(c);
        } else if (c < 0x20) {
            char code[8];
            std::snprintf(code, sizeof code, "\\u%04x", c);
            out += code;
        } else {
            out += char(c);
        }
    }
    return out + '"';
}

static int fail(const char *code) {
    put(std::string("{\"kind\":\"problem\",\"code\":\"") + code + "\"}");
    return 1;
}

struct Word {
    std::string text;
    int64_t from, to;
    float sum;
    int count;
};

struct Job {
    /// Where the piece that is being transcribed starts and ends in the file.
    int64_t offset, end;
    /// The samples already done and all of them, for a progress that only grows.
    size_t done = 0, piece = 0, total = 1;
    int said = -1;
    /// Said with each passage when the file has more than one.
    std::string language;
};

struct Span {
    size_t from, to;
};

/// Where someone speaks. Silences shorter than `apart`, in seconds, stay inside: the model works on thirty seconds at a time, and many small
/// pieces cost more than a little silence.
static bool speech(const std::string &model, const std::vector<float> &samples, int threads, float apart, std::vector<Span> &spans) {
    whisper_vad_context_params how = whisper_vad_default_context_params();
    how.n_threads = threads;
    whisper_vad_context *ctx = whisper_vad_init_from_file_with_params(model.c_str(), how);
    if (!ctx) return false;
    whisper_vad_params params = whisper_vad_default_params();
    params.speech_pad_ms = 200;
    whisper_vad_segments *found = whisper_vad_segments_from_samples(ctx, params, samples.data(), int(samples.size()));
    const bool good = found != nullptr;
    const size_t gap = size_t(apart * WHISPER_SAMPLE_RATE);
    for (int i = 0; good && i < whisper_vad_segments_n_segments(found); i++) {
        // Hundredths of a second.
        const auto at = [&](float t) { return std::min(samples.size(), size_t(std::max(0.0f, t)) * WHISPER_SAMPLE_RATE / 100); };
        const Span span{at(whisper_vad_segments_get_segment_t0(found, i)), at(whisper_vad_segments_get_segment_t1(found, i))};
        if (span.to <= span.from) continue;
        if (!spans.empty() && span.from < spans.back().to + gap) spans.back().to = std::max(spans.back().to, span.to);
        else spans.push_back(span);
    }
    if (good) whisper_vad_free_segments(found);
    whisper_vad_free(ctx);
    return good;
}

static std::string number(float value) {
    char text[32];
    std::snprintf(text, sizeof text, "%.3f", std::isfinite(value) ? value : 0.0f);
    // A computer in Portuguese could write a comma, and that is not JSON.
    for (char *c = text; *c; c++) if (*c == ',') *c = '.';
    return text;
}

static void on_passage(whisper_context *ctx, whisper_state *state, int fresh, void *data) {
    const Job &job = *static_cast<Job *>(data);
    const int total = whisper_full_n_segments_from_state(state);
    for (int i = std::max(0, total - fresh); i < total; i++) {
        // A word is made of pieces, and a letter can be cut between two of them. A word starts where a piece starts with a space.
        std::vector<Word> words;
        const int tokens = whisper_full_n_tokens_from_state(state, i);
        for (int j = 0; j < tokens; j++) {
            const whisper_token_data piece = whisper_full_get_token_data_from_state(state, i, j);
            if (piece.id >= whisper_token_eot(ctx)) continue;
            const std::string text = whisper_full_get_token_text_from_state(ctx, state, i, j);
            if (words.empty() || (!text.empty() && text[0] == ' ')) words.push_back({"", piece.t0, piece.t1, 0, 0});
            Word &word = words.back();
            word.text += text;
            word.to = std::max(word.to, piece.t1);
            word.sum += piece.p;
            word.count++;
        }
        // The library counts in hundredths of a second.
        const auto at = [&](int64_t t) { return std::to_string(std::min(job.end, job.offset + std::max<int64_t>(0, t) * 10)); };
        std::string line = "{\"kind\":\"passage\",\"from\":" + at(whisper_full_get_segment_t0_from_state(state, i)) +
            ",\"to\":" + at(whisper_full_get_segment_t1_from_state(state, i)) +
            ",\"silence\":" + number(whisper_full_get_segment_no_speech_prob_from_state(state, i)) +
            ",\"text\":" + quoted(whisper_full_get_segment_text_from_state(state, i)) + ",\"words\":[";
        for (size_t k = 0; k < words.size(); k++) {
            line += std::string(k ? "," : "") + "{\"text\":" + quoted(words[k].text) + ",\"from\":" + at(words[k].from) +
                ",\"to\":" + at(words[k].to) + ",\"confidence\":" + number(words[k].sum / float(words[k].count)) + "}";
        }
        put(line + (job.language.empty() ? "]}" : "],\"language\":" + quoted(job.language) + "}"));
    }
}

static void on_progress(whisper_context *, whisper_state *, int percent, void *data) {
    Job &job = *static_cast<Job *>(data);
    const double inside = double(job.piece) * std::min(100, std::max(0, percent)) / 100;
    const int all = int(100 * (double(job.done) + inside) / double(job.total));
    if (all <= job.said) return;
    job.said = all;
    put("{\"kind\":\"progress\",\"percent\":" + std::to_string(all) + "}");
}

static FILE *open_file(const std::string &path) {
#ifdef _WIN32
    const int size = MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, nullptr, 0);
    std::wstring wide(size_t(size), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, wide.data(), size);
    return _wfopen(wide.c_str(), L"rb");
#else
    return std::fopen(path.c_str(), "rb");
#endif
}

/// The video cards this program can use, one by line.
static int devices() {
    for (size_t i = 0; i < ggml_backend_dev_count(); i++) {
        ggml_backend_dev_t device = ggml_backend_dev_get(i);
        const auto type = ggml_backend_dev_type(device);
        if (type != GGML_BACKEND_DEVICE_TYPE_GPU && type != GGML_BACKEND_DEVICE_TYPE_IGPU) continue;
        size_t free = 0, total = 0;
        ggml_backend_dev_memory(device, &free, &total);
        put("{\"kind\":\"device\",\"name\":" + quoted(ggml_backend_dev_description(device)) + ",\"memory\":" + std::to_string(total) + "}");
    }
    put("{\"kind\":\"end\",\"language\":null}");
    return 0;
}

static bool read_all(void *into, size_t size) {
    return std::fread(into, 1, size, stdin) == size;
}

/// Hears pieces of sound as they arrive by the standard input, with the model read only once. Each piece is a header of four numbers of 32 bits
/// ("CUEL", its name, how many samples it has, and one when nothing more will be added to it) and then the samples. The answer is its passages, in
/// the time of the piece, and a line that says it is over. The end of the input is the end of the work.
static int live(whisper_context *ctx, whisper_full_params params, const std::string &asked) {
    std::string language = asked;
    std::vector<int16_t> raw;
    std::vector<float> samples;
    for (uint32_t head[4]; read_all(head, sizeof head);) {
        // More than thirty seconds is not a piece of something live, and the model would cut it.
        if (head[0] != 0x4C455543u || head[2] > 30u * WHISPER_SAMPLE_RATE) return fail("arguments");
        raw.resize(head[2]);
        if (!read_all(raw.data(), raw.size() * 2)) return fail("audio");
        const bool whole = (head[3] & 1u) != 0;
        samples.assign(raw.size(), 0.0f);
        std::transform(raw.begin(), raw.end(), samples.begin(), [](int16_t value) { return float(value) / 32768.0f; });
        // The library refuses less than a second.
        if (samples.size() < WHISPER_SAMPLE_RATE + 1600) samples.resize(WHISPER_SAMPLE_RATE + 1600, 0.0f);
        Job job{0, int64_t(raw.size() / 16)};
        job.piece = samples.size();
        whisper_full_params now = params;
        now.new_segment_callback_user_data = &job;
        now.progress_callback = nullptr;
        now.no_context = true;
        now.language = language.c_str();
        // What can still change is only a first look: it has to be fast.
        if (!whole) now.strategy = WHISPER_SAMPLING_GREEDY;
        now.greedy.best_of = 1;
        // The model always looks at thirty seconds. Looking only at the ones that are there, with some room, is many times faster.
        const int needed = int(samples.size() * 1500 / (30 * WHISPER_SAMPLE_RATE)) + 160;
        now.audio_ctx = std::min(1500, (std::max(needed, 384) + 63) / 64 * 64);
        if (now.audio_ctx >= 1472) now.audio_ctx = 0;
        if (whisper_full(ctx, now, samples.data(), int(samples.size())) != 0) return fail("inference");
        const std::string found = whisper_lang_str(whisper_full_lang_id(ctx));
        // Once a whole sentence said which one it is, it is the one of the others: a cough is not a change of language.
        if (language == "auto" && whole && raw.size() >= 2u * WHISPER_SAMPLE_RATE && whisper_full_n_segments(ctx) > 0) language = found;
        put("{\"kind\":\"heard\",\"id\":" + std::to_string(head[1]) + ",\"language\":" + quoted(found) + "}");
    }
    put("{\"kind\":\"end\",\"language\":" + (language == "auto" ? "null" : quoted(language)) + "}");
    return 0;
}

/// A stretch in one language.
struct Tongue {
    Span span;
    int language;
};

/// The language of each stretch, when a file has more than one. `allowed` are the ones that it can be, and none is any of them. A short stretch says
/// little, so it only changes the language when it is very sure.
static bool tongues(whisper_context *ctx, const std::vector<float> &samples, const std::vector<Span> &spans, const std::vector<int> &allowed,
                    int threads, std::vector<Tongue> &out) {
    // The parts of a sentence go together, until there is enough to know.
    std::vector<Span> parts;
    const size_t enough = 4 * WHISPER_SAMPLE_RATE, apart = 2 * WHISPER_SAMPLE_RATE, most = 28 * WHISPER_SAMPLE_RATE;
    for (const Span &span : spans) {
        for (size_t from = span.from; from < span.to; from += most) {
            const Span one{from, std::min(span.to, from + most)};
            if (!parts.empty() && parts.back().to - parts.back().from < enough && one.from < parts.back().to + apart && one.to - parts.back().from < most)
                parts.back().to = one.to;
            else parts.push_back(one);
        }
    }
    std::vector<float> chances(size_t(whisper_lang_max_id()) + 1);
    for (const Span &part : parts) {
        const size_t length = part.to - part.from;
        if (length < 1600) continue;
        if (whisper_pcm_to_mel(ctx, samples.data() + part.from, int(length), threads) != 0) return false;
        int best = whisper_lang_auto_detect(ctx, 0, threads, chances.data());
        if (best < 0) return false;
        for (size_t i = 0; i < allowed.size(); i++) {
            if (i == 0 || chances[size_t(allowed[i])] > chances[size_t(best)]) best = allowed[i];
        }
        const bool sure = length >= enough || chances[size_t(best)] > 0.85f;
        const int language = out.empty() || sure ? best : out.back().language;
        // The model works better on thirty seconds than on five, so neighbours in the same language are one.
        if (!out.empty() && out.back().language == language && part.from < out.back().span.to + 3 * WHISPER_SAMPLE_RATE) out.back().span.to = part.to;
        else out.push_back({part, language});
    }
    return true;
}

static int run(const std::vector<std::string> &list) {
    if (list.size() == 2 && list[1] == "--devices") return devices();
    std::string model, audio, voice, language = "auto", prompt;
    int threads = 4, beam = 5;
    int64_t offset = 0;
    bool gpu = false, is_live = false, many = false;
    std::vector<int> allowed;
    for (size_t i = 1; i < list.size(); i++) {
        const std::string &name = list[i];
        if (name == "--gpu") { gpu = true; continue; }
        if (name == "--live") { is_live = true; continue; }
        if (name == "--many") { many = true; continue; }
        if (i + 1 >= list.size()) return fail("arguments");
        const std::string &value = list[++i];
        if (name == "--model") model = value;
        else if (name == "--audio") audio = value;
        else if (name == "--voice") voice = value;
        else if (name == "--language") language = value;
        else if (name == "--prompt") prompt = value;
        else if (name == "--languages") {
            for (size_t from = 0, to; from < value.size(); from = to + 1) {
                to = std::min(value.find(',', from), value.size());
                const int id = whisper_lang_id(value.substr(from, to - from).c_str());
                if (id < 0) return fail("language");
                allowed.push_back(id);
            }
        }
        else if (name == "--threads") threads = std::atoi(value.c_str());
        else if (name == "--beam") beam = std::atoi(value.c_str());
        else if (name == "--offset") offset = std::atoll(value.c_str());
        else return fail("arguments");
    }
    if (model.empty() || audio.empty() != is_live || offset < 0) return fail("arguments");
    if (language != "auto" && whisper_lang_id(language.c_str()) < 0) return fail("language");

    std::vector<float> samples;
    if (!is_live) {
        FILE *file = open_file(audio);
        if (!file) return fail("audio");
        std::vector<int16_t> piece(1 << 16);
        int64_t skip = offset * 16;
        while (const size_t read = std::fread(piece.data(), 2, piece.size(), file)) {
            for (size_t i = 0; i < read; i++) {
                if (skip > 0) skip--;
                else samples.push_back(float(piece[i]) / 32768.0f);
            }
        }
        const bool broken = std::ferror(file);
        std::fclose(file);
        if (broken) return fail("audio");
    }

    whisper_context_params how = whisper_context_default_params();
    how.use_gpu = gpu;
    whisper_context *ctx = whisper_init_from_file_with_params(model.c_str(), how);
    if (!ctx) return fail("model");
    put("{\"kind\":\"ready\"}");
    // Less than a tenth of a second has no word in it.
    if (!is_live && samples.size() < 1600) {
        put("{\"kind\":\"end\",\"language\":null}");
        whisper_free(ctx);
        return 0;
    }

    whisper_full_params params = whisper_full_default_params(beam > 1 ? WHISPER_SAMPLING_BEAM_SEARCH : WHISPER_SAMPLING_GREEDY);
    params.n_threads = std::min(64, std::max(1, threads));
    params.beam_search.beam_size = std::min(8, std::max(1, beam));
    params.language = language.c_str();
    params.initial_prompt = prompt.empty() ? nullptr : prompt.c_str();
    // Without this, the model forgets it after the first thirty seconds.
    params.carry_initial_prompt = !prompt.empty();
    params.token_timestamps = true;
    params.print_progress = params.print_realtime = params.print_timestamps = params.print_special = false;
    params.new_segment_callback = on_passage;
    params.progress_callback = on_progress;

    if (is_live) {
        const int answer = live(ctx, params, language);
        whisper_free(ctx);
        return answer;
    }
    std::vector<Span> spans;
    if (voice.empty()) spans.push_back({0, samples.size()});
    else if (!speech(voice, samples, params.n_threads, many ? 0.8f : 3.0f, spans)) {
        whisper_free(ctx);
        return fail("voice");
    }
    std::vector<Tongue> stretches;
    if (!many) for (const Span &span : spans) stretches.push_back({span, -1});
    else if (!tongues(ctx, samples, spans, allowed, params.n_threads, stretches)) {
        whisper_free(ctx);
        return fail("inference");
    }
    Job job{0, 0};
    job.total = 0;
    for (const Tongue &one : stretches) job.total += one.span.to - one.span.from;
    params.new_segment_callback_user_data = params.progress_callback_user_data = &job;
    // The language found in the first piece is the one of the others: a cough is not a change of language.
    std::string found;
    /// With more than one, the one of the file is the one that is heard for longer.
    std::vector<size_t> heard(size_t(whisper_lang_max_id()) + 1);
    int answer = 0;
    for (const auto &[span, language_id] : stretches) {
        job.offset = offset + int64_t(span.from / 16);
        job.end = offset + int64_t(span.to / 16);
        job.piece = span.to - span.from;
        // The library refuses less than a tenth of a second.
        if (job.piece >= 1600) {
            if (language_id >= 0) {
                heard[size_t(language_id)] += job.piece;
                job.language = whisper_lang_str(language_id);
                params.language = job.language.c_str();
                // What was said in one language is not the start of another.
                params.no_context = true;
            }
            answer = whisper_full(ctx, params, samples.data() + span.from, int(job.piece));
            if (answer != 0) break;
            if (found.empty() && language_id < 0) {
                found = whisper_lang_str(whisper_full_lang_id(ctx));
                params.language = found.c_str();
            }
        }
        job.done += job.piece;
    }
    whisper_free(ctx);
    if (answer != 0) return fail("inference");
    if (many && !stretches.empty()) found = whisper_lang_str(int(std::max_element(heard.begin(), heard.end()) - heard.begin()));
    put("{\"kind\":\"end\",\"language\":" + (found.empty() ? "null" : quoted(found)) + "}");
    return 0;
}

int main(int count, char **values) {
    std::vector<std::string> list(values, values + count);
#ifdef _WIN32
    // The arguments of main lose the accents, so they are taken again from the system.
    _setmode(_fileno(stdout), _O_BINARY);
    _setmode(_fileno(stdin), _O_BINARY);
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
    LocalFree(wide);
#endif
    try {
        return run(list);
    } catch (const std::bad_alloc &) {
        return fail("memory");
    } catch (...) {
        return fail("unexpected");
    }
}
