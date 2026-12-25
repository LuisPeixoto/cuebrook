<p align="center"><img src="design/brand/app-icon.png" width="112" alt="" /></p>
<h1 align="center">Cuebrook</h1>
<p align="center"><strong>Speech into text, text into any language. All on your own computer.</strong></p>
<p align="center">
  <a href="https://github.com/LuisPeixoto/cuebrook/actions/workflows/ci.yml"><img src="https://github.com/LuisPeixoto/cuebrook/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-C02C17" alt="MIT licence" /></a>
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-17120F" alt="Windows, macOS and Linux" />
</p>

Cuebrook will be a desktop studio for transcription, translation and subtitles. It works offline with free models, asks for no account and no key, and
takes a recording from import to the finished video without another program.

> **It is at the beginning.** Version 0.2 keeps projects and brings in any audio or video. **It does not transcribe yet**: that arrives in
> [phase 3](docs/phases/03-transcription.md).

## Today: version 0.2

| A project | The start screen |
|---|---|
| ![A project with videos and audio, in the light theme](docs/images/project-light.webp) | ![The start screen, in the dark theme](docs/images/home-dark.webp) |

- **Projects** in folders, with tags, favourites, an archive and a bin that keeps for thirty days.
- **Seventeen formats** of audio and video, dropped or chosen, by file or by folder, each one checked before it comes in.
- **The originals are never touched**, and a file that moved is found again.
- **Nothing is lost**: the app can be killed in the middle of an import and goes on the next time.

[Download](https://github.com/LuisPeixoto/cuebrook/releases), [how to open an unsigned version](docs/platforms.md#installing-an-unsigned-version) and
[how to use projects and files](docs/guides/projects-and-import.md).

## Where it is going

These are pictures of the approved design, not of the running app.

| | |
|---|---|
| ![Transcript editor](design/screens/transcript-editor.webp) | ![Subtitle editor in the dark theme](design/screens/subtitle-editor-dark.webp) |
| ![Translation in seven languages](design/screens/languages.webp) | ![Library with search by meaning](design/screens/library.webp) |

## What it will do

- **Transcribe** with local Whisper models or with a service of your choice, with times and confidence for each word.
- **Translate** in context into many languages, with glossaries and Brazilian and European Portuguese apart.
- **Edit** by clicking words and hearing them, with the whole review possible from the keyboard.
- **Subtitle** with reading rules, styles, word highlights, and export to every common format.
- **Render** the finished videos, one for each language.
- **Listen live**, tell speakers apart, clean audio and dub.
- **Understand** names, offices and terms of politics and journalism, and never change what was said.

The [roadmap](docs/roadmap.md) says when each of the 59 screens and 534 requirements arrives, in ten phases.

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
tools/build-ffmpeg.sh   # once, some minutes
npm run tauri dev
```

## Documentation

| Document | What it is for |
|---|---|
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

[MIT](LICENSE). The font Archivo is under the [SIL Open Font License](design/fonts/OFL.txt). Models have licences of their own, and the app will show each one.
