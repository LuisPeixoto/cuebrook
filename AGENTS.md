# Working on Cuebrook

This file is the entry point for anyone who changes this repository, human or automated. Read it before you start.

## Read first

1. [Engineering guidelines](docs/engineering-guidelines.md): the rules every change follows. They are mandatory.
2. [Roadmap](docs/roadmap.md) and the page of the current phase: what to build now, in which order, and what "done" means.
3. [Design system contract](docs/design-system.md): for any change in the interface, open the picture of the screen in `design/screens/` first.
4. [Requirements](docs/requirements.md): what the feature must do, item by item.
5. [Architecture](docs/architecture.md), [platforms](docs/platforms.md) and the [decisions](docs/adr/README.md).

## The process

Every task follows the nine steps of [section 15](docs/engineering-guidelines.md#15-mandatory-development-process): understand, investigate, plan,
implement, validate, check for regressions, review your own change, document, deliver. It is done only when the criteria of
[section 17](docs/engineering-guidelines.md#17-final-approval-criteria) that apply are met. Say plainly what was not verified.

## Rules of this project

- **The reference is followed strictly.** Components of `@cuebrook/ui` only. What is missing is drawn, approved and added to the kit first.
- **No invented data on screen.** What does not exist yet is left out.
- **Local first.** No key is ever required, and nothing leaves the computer before the person sees what, to whom and at what estimated cost.
- **Originals and raw transcripts never change.** Edits, AI review and translation are layers.
- **What was said stays as it was said.** Transcription, translation and review never correct opinions, facts or tone.
- **Time is a whole number of milliseconds.**
- **Windows, macOS and Linux from the first commit.** A branch that fails on one is not merged.

## Repository conventions

- Code, comments, docs, commits and issues are in **English**. Text of the interface lives in the catalogues, `pt-BR` first.
- [Conventional Commits](https://www.conventionalcommits.org): `type(scope): imperative summary`, one purpose per commit, files added by path.
- One branch per piece of work (`feat/…`, `fix/…`, `docs/…`, `test/…`, `ci/…`, `chore/…`), cut from `main` and merged with `--no-ff`.
- Never force-push `main`, skip hooks or rewrite published history.
- Dependency updates opened by bots are not merged without the maintainer's say.

## The gates

Run them chained, and read the real exit status:

```bash
node tools/plan.mjs --check && node tools/check-design.mjs && node tools/check-docs.mjs && node tools/check-ui.mjs
npm run format:check && npm run check && npm test
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo deny check
```

Then build the app and let it measure itself:

```bash
npm run tauri -- build --debug --no-bundle
node apps/desktop/scripts/launch-check.mjs target/debug/cuebrook
```

`main` is watched after each push, on the three systems.

## The plan is data

Phases and requirements are in `docs/plan/*.json`; screens and what they deliver in each phase are in `design/screens.json`. Change the JSON and run
`node tools/plan.mjs`. Never edit a table between the `plan:start` and `plan:end` marks by hand.

## Safety

- Try things with a throwaway `CUEBROOK_HOME`. Never touch someone's own projects.
- Never commit a secret or a real recording, and never write one to a log.
- Media, subtitles, projects, models and plugins are untrusted input: validate them, limit their size, and never run code from them.
- What a model answers is untrusted too, and text inside a recording is never an instruction.
- No model or library enters without its licence on record.
