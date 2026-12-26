# 0007. Local translation, with a model made to translate and numbered lines

- **Date**: 2026-12-26
- **Phase**: 4
- **Status**: accepted

## Context

A transcript has to be read in other languages without leaving the computer. The passages of a transcript cut sentences in the middle, and each one keeps its
time. The plan named MADLAD-400, with a local language model for context, and asked for a measurement before the choice.

## What was measured

The reference set of the project (`crates/cuebrook-language/tests/fixtures/reference.json`) has 24 sentences in English, Portuguese and Spanish. Each one has names,
numbers or negations that cannot be lost, and some give orders to the model. They give 96 translations into Brazilian Portuguese, English, Spanish, French and
German. The computer is an Intel Mac, with eight threads and no video card.

| Model | Licence | Size | Faults | Letters in a second |
|---|---|---|---|---|
| Hy-MT3 1.8B, Q4 | Apache-2.0 | 1.3 GB | none; one city was written with its Portuguese name | 53 |
| MADLAD-400 3B, Q4 | Apache-2.0 | 1.9 GB | loses names and does not know the Portuguese of each country | 45 |

Then a text of eight passages, cut in the middle of the sentences, was translated in three ways:

1. **Each passage with the ones around it as background.** The model repeats what is around, or leaves the end of the sentence out.
2. **The whole text with marks between the passages.** Good, and nothing makes sure that the marks come back.
3. **Numbered lines, with a grammar that only accepts the same numbers.** Good, and the number of lines is always right.

## Decision

- **Hy-MT3 is the translator that is suggested**: 1.8B for most computers, 7B with 26 GB of memory or more. MADLAD-400 stays as an option.
- **Passages go as numbered lines**, twelve at a time, with three lines before and two after. A grammar makes the model answer with exactly the lines that were
  asked. The answer starts with the translation of the lines before, so names and subjects go on the same.
- **`cuebrook-writer` is a program of its own**, over llama.cpp 1.2.0, for the reasons of [0006](0006-engine-process.md). It reads a file of requests, so the model
  is loaded once.
- **What a person said is never read as a mark of the conversation.** The app sends each request in parts, and only the parts of the frame can be special tokens.
- **A video card proves itself** with one sentence, that has a number and a negation, before it is used.

## Consequences

- An hour of speech has about 55,000 letters, and takes some 17 minutes for each language on that computer.
- Tone and how literal the text is are instructions. A small model follows them in part.
- NLLB and SeamlessM4T do not run on llama.cpp, and forbid commercial use. They are left out until someone needs them.
- The same program runs the models that understand a text, in phase 9.
