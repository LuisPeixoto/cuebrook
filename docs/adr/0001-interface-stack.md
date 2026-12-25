# 0001. React and TypeScript, with plain CSS and values only from tokens

**Status:** accepted, phase 1.

## Situation

The requirements ask for Rust, Tauri, React and TypeScript ([PLT-001](../requirements.md#platform-and-architecture)). The interface has dense editors that must
follow a reference strictly, in three webviews.

## Decision

- **React 19, TypeScript and Vite.** No state library until a screen needs one.
- **Plain CSS** with variables written from `design-system/tokens.json`. No utility framework: the reference has a scale of its own, and arbitrary values
  would slip in through brackets.
- **Text in catalogues** from the first screen, `pt-BR` first and `en` beside it.
- `tools/check-ui.mjs` reads the code and fails on values that are not tokens and on sentences outside the catalogues.

## Cost

Class names are written by hand, and very long transcripts will need care so React draws only what is visible. Phase 5 measures that.
