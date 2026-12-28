<p align="center"><img src="design/brand/app-icon.png" width="112" alt="" /></p>
<h1 align="center">Cuebrook</h1>
<p align="center"><strong>Speech into text, text into any language. All on your own computer.</strong></p>
<p align="center">
  <a href="https://github.com/LuisPeixoto/cuebrook/actions/workflows/ci.yml"><img src="https://github.com/LuisPeixoto/cuebrook/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-C02C17" alt="MIT licence" /></a>
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-17120F" alt="Windows, macOS and Linux" />
</p>

Cuebrook is a desktop studio for transcription, translation, subtitles, video, live text and dubbing. It works offline with free models, asks for no account and
no key, and takes a recording from import to the finished video without another program.

> **Version 1.0 is out**, for Windows, macOS and Linux. The installers are not signed yet, and this version does not update itself: see the
> [known limits](CHANGELOG.md#known-limits).

## What it does

| The editor | Subtitles |
|---|---|
| ![A transcript with speakers, states and a waveform](docs/images/editor-light.webp) | ![The subtitle editor, in the dark theme](docs/images/subtitles-dark.webp) |
| ![A summary where each sentence has its moment](docs/images/analysis-light.webp) | ![A live session, with its translation](docs/images/live-dark.webp) |

The pictures are of the interface, with an example library.

- **Eight Whisper models** on your own computer, or a model of your own. The first run suggests one and shows that it works.
- **A time and a confidence for each word**, and a mark on what the model was unsure of. The text is what it heard, with no correction.
- **Nothing is lost**: after a crash or a power cut, a task goes on from the last saved passage.
- **Video cards only when they earn it**: a card has to transcribe a sample right, and faster than the processor.
- **Translation in context** into many languages at once, on this computer or with a service, with glossaries and Brazilian and European Portuguese apart.
- **What a person approved is never replaced**, and a change in the original marks what is outdated.
- **Eight formats of subtitles**, to open and to save, alone or in two languages.
- **Outside services are optional.** The key stays in the keychain of the system, and a question with the price comes before anything is sent.
- **An editor** where a click on a word plays it, with a whole review possible from the keyboard, history and search over everything that was said.
- **Subtitles and finished videos**, with styles, a quality check, and one file for each language.
- **Who speaks**, found with no account, and a sound treatment that keeps every time right.
- **Live**: a meeting written and translated as it happens, with captions over any other app. A crash loses at most a second.
- **Dubbing** with ready voices, in the time of the original, always marked as synthetic. Nobody's voice is imitated.
- **Review and analysis** by a model of your own computer: suggestions one by one, a summary with the moment of each sentence, chapters, quotes and minutes. A false
  or offensive statement comes out with the same words.
- **Names and offices**: a ready glossary of countries, officials and organisations, with date and source.
- **A library that is searched by meaning**, also from one language to another.
- **Plugins** in a box that sees no file, no key and no address that you did not allow, with a kit to make them.
- **A command line, a watched folder and a local API**, off by default, for other programs of your computer.
- **Projects with a password**, that leave the library when they close, and files to share with one.
- **Projects** for seventeen formats of audio and video. The originals are never touched.

[Download](https://github.com/LuisPeixoto/cuebrook/releases), [how to open an unsigned version](docs/platforms.md#installing-an-unsigned-version),
[how to transcribe](docs/guides/transcription.md) and [how to use projects and files](docs/guides/projects-and-import.md).

## The design

These are pictures of the [approved design](docs/screens.md), that the app follows.

| | |
|---|---|
| ![Transcript editor](design/screens/transcript-editor.webp) | ![Subtitle editor in the dark theme](design/screens/subtitle-editor-dark.webp) |
| ![Translation in seven languages](design/screens/languages.webp) | ![Library with search by meaning](design/screens/library.webp) |

The [roadmap](docs/roadmap.md) says in which of the ten phases each of the 59 screens and 534 requirements was made.

## Principles

1. **Local by default.** Nothing leaves the computer without an explicit choice.
2. **The original never changes.** Every edit, human or not, is a layer that can be undone.
3. **Fidelity before style.** The text is what was said, with no political or factual correction.
4. **Engines can be swapped.** A new model changes neither the editor nor the subtitles.

## Build it

You need [Node.js](https://nodejs.org) 22 or newer, [Rust](https://rustup.rs) stable and, on Linux, the
[system packages of Tauri](https://tauri.app/start/prerequisites/#linux).

```bash
git clone https://github.com/LuisPeixoto/cuebrook.git
cd cuebrook
npm ci
tools/build-worker.sh   # once, a minute
tools/build-writer.sh   # once, a minute
tools/build-voice.sh    # once, a minute
tools/build-ffmpeg.sh   # once, some minutes
tools/build-cli.sh      # once, two minutes
node tools/build-notices.mjs
npm run tauri dev
```

## Documentation

| Document | What it is for |
|---|---|
| [Transcription](docs/guides/transcription.md) | Models, video cards, outside services and what to do when something goes wrong |
| [Editor](docs/guides/editor.md) | Reviewing with the keyboard, speakers, history, export, backups and sharing |
| [Subtitles](docs/guides/subtitles.md) | How they are cut, styles, the quality check and files of other programs |
| [Video](docs/guides/video.md) | Finished videos: subtitles in the picture or in tracks, audio tracks, formats and batches |
| [Speakers](docs/guides/speakers.md) | Finding who speaks, checking it, and voice signatures |
| [Sound treatment](docs/guides/sound.md) | Noise, silence, volume, separation of voice and music, and times that stay right |
| [Recording and live](docs/guides/live.md) | Recording, live text and translation, captions over other apps, permissions |
| [Dubbing](docs/guides/dubbing.md) | Synthetic voices in the time of the original |
| [Review and analysis](docs/guides/review-and-analysis.md) | Suggestions, summary, quotes, minutes, names and cross review |
| [Glossaries](docs/guides/glossaries.md) | Terms, offices with date and source, and the ready one of geopolitics |
| [Library](docs/guides/library.md) | Searching everything, by word and by meaning |
| [Translation](docs/guides/translation.md) | Languages, review, glossaries and subtitles of other programs |
| [Projects and files](docs/guides/projects-and-import.md) | Importing, organising and where everything is kept |
| [Plugins](docs/guides/plugins.md) | Installing, allowing and making them |
| [Command line](docs/guides/command-line.md) | `cuebrook` in a terminal |
| [Local API](docs/guides/local-api.md) | Requests of other programs, and the watched folder |
| [Projects with a password](docs/guides/protected-projects.md) | Encrypting, locking and sharing |
| [Updates and uninstalling](docs/guides/updates-and-uninstall.md) | New versions, computers without internet, and what stays |
| [Security review](docs/security-review.md) | Who could attack what, how it was tried and what is left |
| [Roadmap](docs/roadmap.md) | The ten phases, with screens, features, branches and what "done" means |
| [Screens](docs/screens.md) | The approved design of every screen |
| [Design system](docs/design-system.md) | The rules of the interface, and the [kit](design-system/README.md) |
| [Requirements](docs/requirements.md) | What the product must do, item by item |
| [Architecture](docs/architecture.md) | Crates, rules and [decisions](docs/adr/README.md) |
| [Platforms](docs/platforms.md) | What changes on Windows, macOS and Linux |
| [Engineering guidelines](docs/engineering-guidelines.md) | How the work is done, and the known gaps |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Report vulnerabilities in [private](SECURITY.md).

## Licence

[MIT](LICENSE). The font Archivo is under the [SIL Open Font License](design/fonts/OFL.txt), and the drawings of [Twemoji](https://github.com/twitter/twemoji) are under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Models have licences of their own, and the app shows each one.
