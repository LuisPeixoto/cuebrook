# Decisions

Each record says what was decided, why, and what it costs. A decision is changed by a new record, never by editing an old one.

| Number | Decision | Phase |
|---|---|---|
| [0001](0001-interface-stack.md) | React and TypeScript, with plain CSS and values only from tokens | 1 |
| [0002](0002-kit-as-a-package.md) | The kit is a package of its own, and the only way to draw | 1 |
| [0003](0003-the-app-measures-itself.md) | The app measures itself inside the real webview | 1 |

## Still open

| Question | Decided in |
|---|---|
| How FFmpeg ships, and under which licence options | Phase 2, first branch |
| How the engine processes talk, and which builds of whisper.cpp ship | Phase 3, first branch |
| Which local model translates with context | Phase 4, first branch, by measurement |
| Which model finds speakers without asking for an account | Phase 8, first branch, by measurement |
