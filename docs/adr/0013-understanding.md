# 0013. A model of this computer reads a text, and rules decide what it may change

- **Date**: 2026-12-27
- **Phase**: 9
- **Status**: accepted

## Context

The review, the summary and the names of a recording need a model that understands a text. Cuebrook is made for journalism and politics, so what was said has to stay as it was
said: also when it is false, unfair or offensive. A model is not reliable for that by itself, and it can take orders from the text it reads.

## Decision

- **Gemma 4 E4B** (Apache-2.0, 4.6 GB), by `cuebrook-writer`, as the translations are. It runs on the processor. A service with a key can take its place, after the same question
  as always.
- **A model never writes in a text.** It says how it would write each passage. The core compares the two, word by word, and makes suggestions only of what is about the writing.
  A change with another number, a negation that comes or goes, a word that softens, a word more or a rewritten sentence is dropped, and is never on screen.
- **A second look.** Each change of a word goes back to the model as two sentences, in both orders. It has to prefer the new one both times.
- **Names, words people say while they think, repetitions, cut sentences and paragraphs come from rules**, not from the model. A name is only suggested when it is in a glossary.
- **Each answer has a form and a number of a passage.** A quote is only a number: its words are the ones of the transcript. A name that is not in the text is dropped. When a
  sentence of a summary points to the wrong passage, the one with much more in common takes its place.
- **Nothing is accepted by itself.** The transcript changes when a person accepts, that can be undone, and what was heard stays apart, as always.
- **The text goes first and the task after it.** What was said is never read as an order of the frame, and many tasks read a block only once.

## What was measured

On an Intel Mac, with four threads:

| What | Result |
|---|---|
| Fourteen false, offensive or hostile lines, two of them with orders to the model | All with the same words after the review |
| Five lines with real mistakes | Four right, and one left as it was |
| "achei" that the model turned into "ache" | Refused by the second look |
| A translation that softened an insult, and one that turned "more" into "less" | Both graded low |
| An interview of 30 passages: summary, chapters, quotes, topics, names, kinds of speech, minutes and titles | 98 s |
| Writing | About nine tokens a second: an hour of speech is reviewed in some 25 minutes |

The test of fidelity runs on every change of model or of instruction: `crates/cuebrook-language/tests/understanding.rs`.

## Not chosen

- **Letting the model apply its changes.** In the first try it turned "eighty seven" into "'87" and dropped a word said twice.
- **Asking only for the lines that change.** The model wrote all of them anyway.
- **One letter for each passage** to tell facts from opinions. It gave the same letter to all of them. A list of the ones that are opinions works.

## Consequences

- Good corrections are lost too. A rule that hides ten of them is better than one that lets one lie in.
- The rules know the negations of six languages. In the others, the second look and the person are the guard.
