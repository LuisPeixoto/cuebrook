# Architecture

What exists today is marked. The rest is the shape the phases build, and changes only with a [decision](adr/README.md).

```
apps/desktop           the window: Tauri 2 (src-tauri, Rust) and React (src)          exists
design-system          the kit: tokens, components, gallery                            exists
crates/cuebrook-core      domain and rules, with no file, network or window            exists
crates/cuebrook-storage   SQLite, migrations, backup                                   exists
crates/cuebrook-media     FFmpeg, properties of files, light audio, peaks, pictures    exists
crates/cuebrook-library   what the app does with projects and files, and the log       exists
crates/cuebrook-process   runs the programs beside the app, with limits                   exists
crates/cuebrook-engine    the contract of engines, and the local one                    exists
worker                    the program that runs a Whisper model, over whisper.cpp       exists
crates/cuebrook-language  language models: translation, and what understands a text        exists
writer                     the program that runs a language model, over llama.cpp          exists
crates/cuebrook-models    catalogue, downloads, integrity, licences                    exists
crates/cuebrook-network   the only door to the internet, that offline mode closes          exists
crates/cuebrook-providers external services, and the keys in the keychain of the system   exists
crates/cuebrook-subtitles formats, cutting by meaning, rules of reading and styles      exists
crates/cuebrook-draw      draws a subtitle at a moment, for the preview and the video   exists
crates/cuebrook-audio     plays the light copy, and records the microphone and the computer  exists
crates/cuebrook-documents DOCX, PDF and XLSX, with the letters of any writing             exists
crates/cuebrook-voice     who speaks, clean sound, separation, noises, and the voice of the dubbing   exists
voice                     the program that runs those models, over sherpa-onnx           exists
crates/cuebrook-plugins   plugins: their packages, permissions, and the box where they run   exists
crates/cuebrook-api       the server of the local API, and the one of the films on Linux  exists
crates/cuebrook-seal      files that only open with a password, in the format of age     exists
crates/cuebrook-cli       the command of the terminal, and the program of that box       exists
plugins                   three complete plugins, and the list to discover them          exists
releases                  the signed list of versions                                    exists
site                      the page of the project                                        exists
```

## Rules

1. **The interface never talks to a model.** It asks the core for a task and receives events. Changing Whisper for a service changes neither the editor
   nor the subtitles.
2. **Models run in a process of their own.** Lack of memory or a crash takes down one task.
3. **Each engine declares what it can do**: languages, times by word, direct translation, GPU, pause. The interface shows only that.
4. **Time is a whole number of milliseconds.** Nothing accumulates drift.
5. **Text lives in layers.** Raw transcript, human edits, AI review and translation are separate records of the same passage. The raw one never changes.
6. **Media stays out of the database**, and originals are opened only to be read.
7. **Tracks from the start.** A media has any number of audio and subtitle tracks, so dubbing needs no rework.
8. **Everything is bounded**: sizes, times, memory, retries. Limits are written in the guides.
9. **A model never writes in a text.** It proposes, rules drop what is not about the writing, and a person accepts. What it says about a text has the number of a passage.
10. **A treated sound has a map of its times.** What is heard in it is written in the time of the original.
11. **What is recorded is on the disk within a second**, and the file is made from there, so a crash and a normal end follow the same path.
12. **A plugin only reads and writes lines.** It has no file, no network and no window. What it wants, it asks the app for.
13. **What arrives is checked against a promise** that came by a safer way: a pinned checksum, or a list with a signature.
14. **One function answers for the data folder**, and `CUEBROOK_HOME` replaces it in tests and demonstrations.

## Between the core and the window

Commands return a value or a sentence a person can read. Long work sends events. No raw audio or video crosses over: the window receives peaks, frames and
addresses. **The window never names a file.** The core opens the dialog of the system and receives what is dropped, and the window answers with the number of
each file in the list, so nothing that runs in the webview can point the core at another one. A problem crosses over as a code, that the catalogue of the
interface turns into a sentence. The window has no other power: no file system, no shell, no network, and a strict content policy.
