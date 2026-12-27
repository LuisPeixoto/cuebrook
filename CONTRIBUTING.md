# Contributing to Cuebrook

Thank you for helping. By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

Read [AGENTS.md](AGENTS.md): it has the rules, the order of reading and the gates. The [roadmap](docs/roadmap.md) says what is being built now. Open an
issue before anything bigger than a small correction.

## Setup

You need [Node.js](https://nodejs.org) 22 or newer, [Rust](https://rustup.rs) stable and, on Linux, the
[system packages of Tauri](https://tauri.app/start/prerequisites/#linux).

```bash
git clone https://github.com/LuisPeixoto/cuebrook.git
cd cuebrook
npm ci
tools/build-worker.sh   # once, a minute: the program that runs Whisper models (needs CMake)
tools/build-writer.sh   # once, a minute: the program that runs language models
tools/build-voice.sh    # once, a minute: the program that knows voices
tools/build-ffmpeg.sh   # once, some minutes: the FFmpeg that ships with the app (needs a C compiler and nasm)
tools/build-cli.sh      # once, and again when crates/cuebrook-cli or the plugins change: the command of the terminal
node tools/build-notices.mjs       # once, and when a dependency changes: the licences that ship with the app
node tools/check-engines.mjs <target triple>   # opens each program that was built, and says why when one does not run
npm run tauri dev                  # opens the app and reloads as you change it
npm run dev -w @cuebrook/ui        # the kit alone, in a browser
```

On Windows, `tools/build-ffmpeg.sh x86_64-pc-windows-msvc` runs inside [MSYS2](https://www.msys2.org) (MINGW64), with the packages listed in
`.github/actions/ffmpeg/action.yml`.

Set `CUEBROOK_HOME` to a temporary folder to keep your own settings out of the way. To see the design, open `design/screens/home.html` in a browser.

## Workflow

1. Create a branch from `main`: `feat/…`, `fix/…`, `docs/…`, `test/…`, `ci/…` or `chore/…`.
2. Make small commits with [Conventional Commits](https://www.conventionalcommits.org).
3. Run the [gates](AGENTS.md#the-gates), then open a pull request and fill in the template.

## Changing the plan

Phases, requirements and screens are data. Edit `docs/plan/*.json` or `design/screens.json`, then run `node tools/plan.mjs` to write the tables again.

## Changes in the interface

Follow the [design system contract](docs/design-system.md). Put the picture of the app beside the picture of the reference in the pull request, and say on
which systems you tried it.
