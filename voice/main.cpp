// What the app does with voices (docs/adr/0011-voices.md): who speaks when, a voice without noise, a voice without music, and what else is
// heard. It takes everything by arguments, reads raw sound from files and answers with one JSON object by line. It opens no connection.
//
//   cuebrook-voice turns    --segments MODEL --voices MODEL --audio FILE [--people 0] [--near 0.6] [--signatures 1] [--block 3600]
//   cuebrook-voice clean    --model MODEL --audio FILE --out FILE [--limit 0]
//   cuebrook-voice separate --voice MODEL --rest MODEL --audio FILE --out FILE --out-rest FILE
//   cuebrook-voice listen   --model MODEL --labels FILE --audio FILE
//   cuebrook-voice know     --voices MODEL
//   cuebrook-voice speak    --duration MODEL --text MODEL --shape MODEL --wave MODEL --out FOLDER --rate 44100 --hop 3072 --latent 144
//
// `turns` and `listen` read 16 kHz, one channel, 16 bits. `clean` reads and writes 48 kHz, one channel, 32-bit floats. `separate` reads and
// writes 44.1 kHz, two channels, 32-bit floats. `know` reads pieces of speech by the standard input while someone speaks, as `cuebrook-worker --live`
// does, and answers with the signature of the voice of each one. `speak` says texts with the four models of Supertonic. It takes them by the standard
// input too, already as the numbers of their letters, and leaves each one in the folder as 32-bit floats, one channel.
#include "sherpa-onnx/c-api/cxx-api.h"

#include "onnxruntime_cxx_api.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <map>
#include <random>
#include <string>
#include <vector>

#ifdef _WIN32
// Without this, the names min and max of the system hide the ones of C++.
#define NOMINMAX
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#endif

namespace voice = sherpa_onnx::cxx;

namespace {

void put(const std::string &line) {
    std::fwrite(line.data(), 1, line.size(), stdout);
    std::fputc('\n', stdout);
    // The app was killed: nobody listens, and going on would only heat the computer.
    if (std::fflush(stdout) != 0) std::_Exit(3);
}

[[noreturn]] void fail(const char *code) {
    put(std::string("{\"kind\":\"problem\",\"code\":\"") + code + "\"}");
    std::_Exit(1);
}

std::string quoted(const std::string &text) {
    std::string out = "\"";
    for (unsigned char c : text) {
        if (c == '"' || c == '\\') out += '\\';
        if (c >= 0x20) out += char(c);
    }
    return out + '"';
}

/// Said once for each new whole number, so a long file does not fill the pipe.
void progress(double done) {
    static int last = -1;
    const int percent = int(std::clamp(done, 0.0, 1.0) * 100);
    if (percent <= last) return;
    last = percent;
    put("{\"kind\":\"progress\",\"percent\":" + std::to_string(percent) + "}");
}

using Options = std::map<std::string, std::string>;

const std::string &asked(const Options &options, const char *name) {
    const auto found = options.find(name);
    if (found == options.end()) fail("options");
    return found->second;
}

double number(const Options &options, const char *name, double otherwise) {
    const auto found = options.find(name);
    return found == options.end() ? otherwise : std::atof(found->second.c_str());
}

/// A path is UTF-8 on every system, and only Windows has to be told.
std::fstream open(const std::string &path, std::ios::openmode how, const char *code) {
#ifdef _WIN32
    const int size = MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, nullptr, 0);
    std::wstring wide(size, L'\0');
    MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, wide.data(), size);
    std::fstream file(wide.c_str(), how | std::ios::binary);
#else
    std::fstream file(path, how | std::ios::binary);
#endif
    if (!file) fail(code);
    return file;
}

/// Raw sound in the disk, read by pieces: a day of it never enters the memory at once.
template <typename T> class Sound {
  public:
    explicit Sound(const std::string &path) : file(open(path, std::ios::in, "audio")) {
        file.seekg(0, std::ios::end);
        count = size_t(file.tellg()) / sizeof(T);
        if (count == 0) fail("audio");
    }

    std::vector<T> read(size_t from, size_t to) {
        std::vector<T> piece(std::min(to, count) - from);
        file.clear();
        file.seekg(std::streamoff(from * sizeof(T)));
        file.read(reinterpret_cast<char *>(piece.data()), std::streamsize(piece.size() * sizeof(T)));
        if (!file) fail("audio");
        return piece;
    }

    size_t count = 0;

  private:
    std::fstream file;
};

std::vector<float> speech(Sound<int16_t> &sound, size_t from, size_t to) {
    const auto raw = sound.read(from, to);
    std::vector<float> all(raw.size());
    std::transform(raw.begin(), raw.end(), all.begin(), [](int16_t value) { return float(value) / 32768.0f; });
    return all;
}

void write(std::fstream &file, const std::vector<float> &piece, size_t count) {
    file.write(reinterpret_cast<const char *>(piece.data()), std::streamsize(count * sizeof(float)));
    if (!file) fail("disk");
}

struct Turn {
    double from, to;
    int who;
};

/// Someone, by the sound of the voice. The signature grows with everything that was heard from this person.
struct Voice {
    std::vector<float> sum;
    double first = 0;
};

double alike(const std::vector<float> &one, const std::vector<float> &other) {
    double both = 0, left = 0, right = 0;
    for (size_t at = 0; at < one.size() && at < other.size(); ++at) {
        both += double(one[at]) * other[at];
        left += double(one[at]) * one[at];
        right += double(other[at]) * other[at];
    }
    return left > 0 && right > 0 ? both / std::sqrt(left * right) : 0;
}

constexpr size_t RATE = 16000;
/// What is enough of a voice to know it, in seconds.
constexpr double ENOUGH = 40;

/// The signature of each person of a block, from the moments when nobody else speaks.
std::vector<Voice> signatures(const voice::SpeakerEmbeddingExtractor &ear, const std::vector<float> &sound, const std::vector<Turn> &turns,
                              int people) {
    std::vector<Voice> found(people);
    for (int who = 0; who < people; ++who) {
        std::vector<Turn> mine;
        found[who].first = 1e12;
        for (const auto &turn : turns) {
            if (turn.who != who) continue;
            found[who].first = std::min(found[who].first, turn.from);
            const bool alone = std::none_of(turns.begin(), turns.end(), [&](const Turn &other) {
                return other.who != who && other.from < turn.to && other.to > turn.from;
            });
            if (alone) mine.push_back(turn);
        }
        if (mine.empty()) {
            std::copy_if(turns.begin(), turns.end(), std::back_inserter(mine), [&](const Turn &turn) { return turn.who == who; });
        }
        // The longest ones say more of a voice than many short ones.
        std::sort(mine.begin(), mine.end(), [](const Turn &a, const Turn &b) { return a.to - a.from > b.to - b.from; });
        const auto stream = ear.CreateStream();
        double heard = 0;
        for (const auto &turn : mine) {
            if (heard >= ENOUGH) break;
            const size_t from = std::min(size_t(turn.from * RATE), sound.size());
            const size_t to = std::min(size_t(std::min(turn.to, turn.from + ENOUGH) * RATE), sound.size());
            if (to > from) stream.AcceptWaveform(int32_t(RATE), sound.data() + from, int32_t(to - from));
            heard += turn.to - turn.from;
        }
        stream.InputFinished();
        if (ear.IsReady(&stream)) found[who].sum = ear.ComputeEmbedding(&stream);
        for (auto &value : found[who].sum) value *= float(std::min(heard, ENOUGH));
    }
    return found;
}

void turns(const Options &options, int threads) {
    voice::OfflineSpeakerDiarizationConfig config;
    config.segmentation.pyannote.model = asked(options, "segments");
    config.segmentation.num_threads = threads;
    config.embedding.model = asked(options, "voices");
    config.embedding.num_threads = threads;
    config.min_duration_on = 0.2f;
    config.min_duration_off = 0.4f;
    const int people = int(number(options, "people", 0));
    const double likeness = number(options, "near", 0.6);
    const bool signed_ = number(options, "signatures", 0) > 0;

    Sound<int16_t> sound(asked(options, "audio"));
    // Looking for groups takes memory with the square of the length, so what is long is read hour by hour, and the voices tell who is who.
    // A last piece that is short goes with the one before it.
    const size_t hour = RATE * size_t(std::max(10.0, number(options, "block", 3600)));
    const size_t blocks = std::max<size_t>(1, (sound.count + hour / 2) / hour);
    config.clustering.num_clusters = blocks == 1 ? people : 0;
    config.clustering.threshold = float(likeness);
    const auto engine = voice::OfflineSpeakerDiarization::Create(config);
    if (!engine.Get()) fail("model");
    const auto ear = voice::SpeakerEmbeddingExtractor::Create(config.embedding);
    if (!ear.Get()) fail("model");

    std::vector<Turn> all;
    std::vector<Voice> known;
    for (size_t block = 0; block < blocks; ++block) {
        const size_t from = block * hour, to = block + 1 == blocks ? sound.count : from + hour;
        const auto piece = speech(sound, from, to);
        const auto found = engine.Process(piece.data(), int32_t(piece.size()), [&](int32_t done, int32_t total) {
            if (total > 0) progress((double(block) + 0.95 * double(done) / total) / double(blocks));
        });
        std::vector<Turn> here;
        int count = 0;
        for (const auto &one : found) {
            here.push_back({one.start, one.end, one.speaker});
            count = std::max(count, one.speaker + 1);
        }
        if (here.empty()) continue;
        auto voices = blocks == 1 && !signed_ ? std::vector<Voice>(count) : signatures(ear, piece, here, count);
        // Who is who: the nearest voice of the hours before, and each one of them only once.
        std::vector<int> names(count, -1);
        std::vector<bool> taken(known.size(), false);
        for (int turn = 0; turn < count && !known.empty(); ++turn) {
            double best = 1 - likeness;
            int mine = -1, theirs = -1;
            for (int who = 0; who < count; ++who) {
                for (size_t old = 0; names[who] < 0 && old < taken.size(); ++old) {
                    const double now = taken[old] ? 0 : alike(voices[who].sum, known[old].sum);
                    if (now > best) best = now, mine = who, theirs = int(old);
                }
            }
            if (mine < 0) break;
            names[mine] = theirs;
            taken[theirs] = true;
            for (size_t at = 0; at < voices[mine].sum.size(); ++at) known[theirs].sum[at] += voices[mine].sum[at];
        }
        for (int who = 0; who < count; ++who) {
            if (names[who] >= 0) continue;
            names[who] = int(known.size());
            known.push_back(voices[who]);
        }
        const double start = double(from) / RATE;
        for (const auto &one : here) all.push_back({one.from + start, one.to + start, names[one.who]});
    }

    // More people than there are: the two that sound most alike are one, until the number is right.
    std::vector<int> into(known.size());
    for (size_t at = 0; at < into.size(); ++at) into[at] = int(at);
    for (size_t left = known.size(); blocks > 1 && people > 0 && left > size_t(people); --left) {
        double best = -2;
        size_t one = 0, other = 0;
        for (size_t a = 0; a < known.size(); ++a) {
            for (size_t b = a + 1; b < known.size(); ++b) {
                if (into[a] != int(a) || into[b] != int(b)) continue;
                const double now = alike(known[a].sum, known[b].sum);
                if (now > best) best = now, one = a, other = b;
            }
        }
        for (size_t at = 0; at < known[other].sum.size() && at < known[one].sum.size(); ++at) known[one].sum[at] += known[other].sum[at];
        for (auto &name : into) name = name == int(other) ? int(one) : name;
    }

    // The first who speaks is the first one.
    std::sort(all.begin(), all.end(), [](const Turn &a, const Turn &b) { return a.from < b.from; });
    std::map<int, int> order;
    for (const auto &turn : all) {
        const int who = order.emplace(into[turn.who], int(order.size())).first->second;
        put("{\"kind\":\"turn\",\"from\":" + std::to_string(std::llround(turn.from * 1000)) + ",\"to\":" + std::to_string(std::llround(turn.to * 1000)) +
            ",\"who\":" + std::to_string(who) + "}");
    }
    for (const auto &[old, who] : order) {
        if (!signed_ || known[old].sum.empty()) continue;
        double size = 0;
        for (const float value : known[old].sum) size += double(value) * value;
        std::string line = "{\"kind\":\"voice\",\"who\":" + std::to_string(who) + ",\"signature\":[";
        for (size_t at = 0; at < known[old].sum.size(); ++at) {
            char value[24];
            std::snprintf(value, sizeof value, "%s%.5f", at ? "," : "", known[old].sum[at] / std::sqrt(size));
            line += value;
        }
        put(line + "]}");
    }
}

/// Each part goes a little into the next one, and there one fades into the other, so nobody hears where they meet.
class Joined {
  public:
    explicit Joined(const std::string &path) : file(open(path, std::ios::out, "disk")) {}

    void add(std::vector<float> now, size_t length, size_t whole) {
        now.resize(length, 0.0f);
        for (size_t at = 0; at < std::min(tail.size(), now.size()); ++at) {
            const float in = float(at) / float(tail.size());
            now[at] = now[at] * in + tail[at] * (1.0f - in);
        }
        write(file, now, whole);
        tail.assign(now.begin() + std::ptrdiff_t(whole), now.end());
    }

    void close() {
        file.close();
        if (!file) fail("disk");
    }

  private:
    std::fstream file;
    std::vector<float> tail;
};

void clean(const Options &options, int threads) {
    voice::OfflineSpeechDenoiserConfig config;
    config.model.dpdfnet.model = asked(options, "model");
    // How much of the noise can go, in decibels. Zero is all of it.
    config.model.dpdfnet.attenuation_limit_db = float(number(options, "limit", 0));
    config.model.num_threads = threads;
    const auto engine = voice::OfflineSpeechDenoiser::Create(config);
    const size_t rate = 48000;
    if (!engine.Get() || engine.GetSampleRate() != int32_t(rate)) fail("model");
    Sound<float> sound(asked(options, "audio"));
    Joined out(asked(options, "out"));
    const size_t part = rate * 30, lean = rate / 2;
    for (size_t from = 0; from < sound.count; from += part) {
        const auto piece = sound.read(from, from + part + lean);
        const size_t whole = std::min(part, piece.size());
        out.add(engine.Run(piece.data(), int32_t(piece.size()), int32_t(rate)).samples, piece.size(), whole);
        progress(double(from + whole) / double(sound.count));
    }
    out.close();
}

void separate(const Options &options, int threads) {
    voice::OfflineSourceSeparationConfig config;
    config.model.spleeter.vocals = asked(options, "voice");
    config.model.spleeter.accompaniment = asked(options, "rest");
    config.model.num_threads = threads;
    const auto engine = voice::OfflineSourceSeparation::Create(config);
    if (!engine.Get()) fail("model");
    const size_t rate = 44100;
    Sound<float> sound(asked(options, "audio"));
    Joined outs[2] = {Joined(asked(options, "out")), Joined(asked(options, "out-rest"))};
    const size_t count = sound.count / 2, part = rate * 20, lean = rate / 2;
    for (size_t from = 0; from < count; from += part) {
        const auto both = sound.read(from * 2, std::min(count, from + part + lean) * 2);
        const size_t length = both.size() / 2, whole = std::min(part, length);
        std::vector<float> sides[2] = {std::vector<float>(length), std::vector<float>(length)};
        for (size_t at = 0; at < both.size(); ++at) sides[at % 2][at / 2] = both[at];
        const float *list[2] = {sides[0].data(), sides[1].data()};
        const auto answer = engine.Process(list, 2, int32_t(length), int32_t(rate));
        if (answer.stems.size() < 2) fail("model");
        for (int stem = 0; stem < 2; ++stem) {
            const auto &found = answer.stems[stem].samples;
            if (found.size() < 2) fail("model");
            std::vector<float> mixed(length * 2, 0.0f);
            for (size_t at = 0; at < mixed.size(); ++at) {
                if (at / 2 < found[at % 2].size()) mixed[at] = found[at % 2][at / 2];
            }
            outs[stem].add(std::move(mixed), length * 2, whole * 2);
        }
        progress(double(from + whole) / double(count));
    }
    for (auto &out : outs) out.close();
}

void listen(const Options &options, int threads) {
    voice::AudioTaggingConfig config;
    config.model.ced = asked(options, "model");
    config.model.num_threads = threads;
    config.labels = asked(options, "labels");
    config.top_k = 6;
    auto engine = voice::AudioTagging::Create(config);
    if (!engine.Get()) fail("model");
    Sound<int16_t> sound(asked(options, "audio"));
    const size_t part = RATE * 5;
    for (size_t from = 0; from < sound.count; from += part) {
        const auto piece = speech(sound, from, from + part);
        // Less than a second says nothing of what it is.
        if (piece.size() < RATE) break;
        const auto stream = engine.CreateStream();
        stream.AcceptWaveform(int32_t(RATE), piece.data(), int32_t(piece.size()));
        for (const auto &event : engine.Compute(&stream)) {
            char chance[16];
            std::snprintf(chance, sizeof chance, "%.3f", event.prob);
            put("{\"kind\":\"event\",\"from\":" + std::to_string(from / 16) + ",\"to\":" + std::to_string((from + piece.size()) / 16) +
                ",\"index\":" + std::to_string(event.index) + ",\"name\":" + quoted(event.name) + ",\"chance\":" + chance + "}");
        }
        progress(double(from + piece.size()) / double(sound.count));
    }
}

/// Each piece is a header of four numbers of 32 bits ("CUEL", its name, how many samples it has, and zero) and its samples: 16 kHz, 16 bits.
void know(const Options &options, int threads) {
    voice::SpeakerEmbeddingExtractorConfig config;
    config.model = asked(options, "voices");
    config.num_threads = threads;
    const auto ear = voice::SpeakerEmbeddingExtractor::Create(config);
    if (!ear.Get()) fail("model");
    put("{\"kind\":\"ready\"}");
    std::vector<int16_t> raw;
    std::vector<float> sound;
    for (uint32_t head[4]; std::fread(head, 1, sizeof head, stdin) == sizeof head;) {
        if (head[0] != 0x4C455543u || head[2] > 60u * RATE) fail("options");
        raw.resize(head[2]);
        if (std::fread(raw.data(), 2, raw.size(), stdin) != raw.size()) fail("audio");
        sound.assign(raw.size(), 0.0f);
        std::transform(raw.begin(), raw.end(), sound.begin(), [](int16_t value) { return float(value) / 32768.0f; });
        const auto stream = ear.CreateStream();
        stream.AcceptWaveform(int32_t(RATE), sound.data(), int32_t(sound.size()));
        stream.InputFinished();
        std::string line = "{\"kind\":\"voice\",\"who\":" + std::to_string(head[1]) + ",\"signature\":[";
        if (ear.IsReady(&stream)) {
            const auto found = ear.ComputeEmbedding(&stream);
            for (size_t at = 0; at < found.size(); ++at) {
                char value[24];
                std::snprintf(value, sizeof value, "%s%.5f", at ? "," : "", found[at]);
                line += value;
            }
        }
        put(line + "]}");
    }
}

/// A model of ONNX that is run by hand.
class Part {
  public:
    Part(Ort::Env &env, const Ort::SessionOptions &how, const std::string &path, std::vector<const char *> takes, const char *gives)
        : session(env, std::filesystem::u8path(path).c_str(), how), takes(std::move(takes)), gives(gives) {}

    std::vector<float> run(std::vector<Ort::Value> &given, std::vector<int64_t> *shape = nullptr) {
        auto out = session.Run(Ort::RunOptions{nullptr}, takes.data(), given.data(), given.size(), &gives, 1);
        const auto info = out[0].GetTensorTypeAndShapeInfo();
        if (shape) *shape = info.GetShape();
        const float *data = out[0].GetTensorData<float>();
        return {data, data + info.GetElementCount()};
    }

  private:
    Ort::Session session;
    std::vector<const char *> takes;
    const char *gives;
};

/// Each request is six numbers of 32 bits ("CUEL", its name, how many letters, how many steps, the speed in thousandths, and zero), the numbers of the
/// letters, and the two parts of the voice: 12800 and 128 floats. With no steps, only its length is said.
void speak(const Options &options, int threads) {
    const size_t rate = size_t(number(options, "rate", 44100)), hop = size_t(number(options, "hop", 3072)), latent = size_t(number(options, "latent", 144));
    if (rate < 8000 || hop < 1 || latent < 1 || latent > 4096) fail("options");
    Ort::Env env(ORT_LOGGING_LEVEL_ERROR, "speak");
    Ort::SessionOptions how;
    how.SetIntraOpNumThreads(threads);
    how.SetGraphOptimizationLevel(GraphOptimizationLevel::ORT_ENABLE_ALL);
    Part duration(env, how, asked(options, "duration"), {"text_ids", "style_dp", "text_mask"}, "duration");
    Part text(env, how, asked(options, "text"), {"text_ids", "style_ttl", "text_mask"}, "text_emb");
    Part shape(env, how, asked(options, "shape"), {"noisy_latent", "text_emb", "style_ttl", "text_mask", "latent_mask", "total_step", "current_step"},
               "denoised_latent");
    Part wave(env, how, asked(options, "wave"), {"latent"}, "wav_tts");
    const auto memory = Ort::MemoryInfo::CreateCpu(OrtArenaAllocator, OrtMemTypeDefault);
    const auto floats = [&](std::vector<float> &data, const std::vector<int64_t> &size) {
        return Ort::Value::CreateTensor<float>(memory, data.data(), data.size(), size.data(), size.size());
    };
    put("{\"kind\":\"ready\"}");
    std::vector<float> style(12800), pace(128);
    const std::vector<int64_t> style_size{1, 50, 256}, pace_size{1, 8, 16};
    for (uint32_t head[6]; std::fread(head, 1, sizeof head, stdin) == sizeof head;) {
        const size_t count = head[2];
        if (head[0] != 0x4C455543u || count == 0 || count > 4000 || head[3] > 64 || head[4] < 250 || head[4] > 4000) fail("options");
        std::vector<int32_t> letters(count);
        if (std::fread(letters.data(), 4, count, stdin) != count || std::fread(style.data(), 4, style.size(), stdin) != style.size() ||
            std::fread(pace.data(), 4, pace.size(), stdin) != pace.size())
            fail("options");
        std::vector<int64_t> ids(letters.begin(), letters.end());
        const std::vector<int64_t> ids_size{1, int64_t(count)}, mask_size{1, 1, int64_t(count)};
        std::vector<float> mask(count, 1.0f);
        const auto numbers = [&] { return Ort::Value::CreateTensor<int64_t>(memory, ids.data(), ids.size(), ids_size.data(), ids_size.size()); };

        std::vector<Ort::Value> given;
        given.push_back(numbers());
        given.push_back(floats(pace, pace_size));
        given.push_back(floats(mask, mask_size));
        const double seconds = duration.run(given).at(0) * 1000.0 / head[4];
        // More than a minute for one sentence is a model that lost itself.
        if (!(seconds > 0.0 && seconds < 90.0)) fail("model");
        const auto length = size_t(seconds * double(rate));
        if (head[3] > 0) {
            given.clear();
            given.push_back(numbers());
            given.push_back(floats(style, style_size));
            given.push_back(floats(mask, mask_size));
            std::vector<int64_t> meaning_size;
            auto meaning = text.run(given, &meaning_size);
            const size_t frames = (length + hop - 1) / hop;
            const std::vector<int64_t> sound_size{1, int64_t(latent), int64_t(frames)}, frames_size{1, 1, int64_t(frames)}, one{1};
            // The same text gives the same sound, so a sentence that was approved is never another one the next time.
            std::mt19937 chance(uint32_t(count) * 2654435761u + uint32_t(letters[count / 2]));
            std::normal_distribution<float> noise(0.0f, 1.0f);
            std::vector<float> sound(latent * frames), here(frames, 1.0f), steps{float(head[3])}, step{0.0f};
            for (auto &value : sound) value = noise(chance);
            for (uint32_t at = 0; at < head[3]; ++at) {
                step[0] = float(at);
                given.clear();
                given.push_back(floats(sound, sound_size));
                given.push_back(floats(meaning, meaning_size));
                given.push_back(floats(style, style_size));
                given.push_back(floats(mask, mask_size));
                given.push_back(floats(here, frames_size));
                given.push_back(floats(steps, one));
                given.push_back(floats(step, one));
                sound = shape.run(given);
                if (sound.size() != latent * frames) fail("model");
            }
            given.clear();
            given.push_back(floats(sound, sound_size));
            auto said = wave.run(given);
            said.resize(std::min(said.size(), length));
            auto out = open(asked(options, "out") + "/" + std::to_string(head[1]) + ".f32", std::ios::out, "disk");
            write(out, said, said.size());
            out.close();
            if (!out) fail("disk");
        }
        put("{\"kind\":\"spoken\",\"id\":" + std::to_string(head[1]) + ",\"length\":" + std::to_string(std::llround(seconds * 1000)) + "}");
    }
}

int run(const std::vector<std::string> &words) {
    if (words.size() < 2 || words.size() % 2 != 0) fail("options");
    Options options;
    for (size_t at = 2; at < words.size(); at += 2) {
        if (words[at].rfind("--", 0) != 0) fail("options");
        options[words[at].substr(2)] = words[at + 1];
    }
    const int threads = std::clamp(int(number(options, "threads", 4)), 1, 64);
    try {
        if (words[1] == "turns") turns(options, threads);
        else if (words[1] == "clean") clean(options, threads);
        else if (words[1] == "separate") separate(options, threads);
        else if (words[1] == "listen") listen(options, threads);
        else if (words[1] == "know") know(options, threads);
        else if (words[1] == "speak") speak(options, threads);
        else fail("options");
    } catch (const std::bad_alloc &) {
        fail("memory");
    } catch (const std::exception &) {
        fail("model");
    }
    put("{\"kind\":\"end\"}");
    return 0;
}

} // namespace

#ifdef _WIN32
int wmain(int count, wchar_t **list) {
    _setmode(_fileno(stdout), _O_BINARY);
    _setmode(_fileno(stdin), _O_BINARY);
    std::vector<std::string> words;
    for (int at = 0; at < count; ++at) {
        const int size = WideCharToMultiByte(CP_UTF8, 0, list[at], -1, nullptr, 0, nullptr, nullptr);
        std::string word(size, '\0');
        WideCharToMultiByte(CP_UTF8, 0, list[at], -1, word.data(), size, nullptr, nullptr);
        word.pop_back();
        words.push_back(word);
    }
    return run(words);
}
#else
int main(int count, char **list) { return run(std::vector<std::string>(list, list + count)); }
#endif
