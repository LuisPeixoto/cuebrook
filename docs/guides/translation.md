# Translation

A translation is another text beside the transcript. Each passage keeps the time of the original, and the original never changes.

![A translation beside its original](../images/translation-light.webp)

## Translating

Open a file of a project, go to *Translation* and choose *New translation*:

1. **Languages.** As many as you want. Brazilian and European Portuguese are two languages.
2. **Engine.** A model of this computer, or an outside service with a key: OpenAI, DeepL, Google, or one that speaks as OpenAI does.
3. **How.** The tone, and how close to the words of the original.
4. **Glossaries** that are used in the project come in by themselves.

*New transcription* can also start the translation when the transcript is ready.

| Model | Download | Memory | For |
|---|---|---|---|
| Hy-MT3 1.8B | 1.3 GB | 2 GB | The suggestion for most computers |
| Hy-MT3 7B | 5.1 GB | 6.5 GB | Better with context and idioms, and slower |
| MADLAD-400 3B | 1.9 GB | 2.4 GB | Rare languages. It does not tell apart the Portuguese of each country |
| Gemma 4 E4B | 4.6 GB | 6 GB | A general model |

Without a video card, an hour of speech takes about 17 minutes for each language with the smallest one.

## Reviewing

| State | What it means |
|---|---|
| Pending | A machine wrote it, and nobody looked yet |
| Reviewed | A person read it |
| Approved | It is locked. A new translation never replaces it |
| Outdated | The original changed after it was translated. *Keep it*, or *Translate again* |

Arrows change passage, Enter edits, Esc leaves. What is typed is saved by itself, and every change can be undone.

The same language can have more than one version, made with another engine or another tone. *Compare versions* shows them passage by passage and takes the best
sentence of each one.

## Glossaries

| Rule | What it does |
|---|---|
| Translate | Writes the word you gave for each language |
| Keep | Leaves the term as it is |
| Preferred spelling | The right form, for the names that are often written wrong |

A term that did not come out as it should is listed beside the passage. Nothing is changed without showing you.

*Import CSV* reads a table with a column `term`, and any of these: `rule` (`translate`, `keep`, `prefer`), `wrong`, `note`, and the code of a language, such as
`pt-BR`.

## Subtitles that are ready

*Open existing subtitles*, in *Start*, reads SRT, VTT, ASS, SSA, SBV, CSV and JSON, in any encoding. They can be translated, reviewed or only converted. The times
stay as they came.

## Exporting

In *Languages*, each language is exported alone or with the original under each passage, as TXT, SRT, VTT, ASS, CSV or JSON.

## Limits

- A model can make mistakes. In the reference set of the project, no name, number or negation was lost in 96 translations of single sentences.
- What a person said is translated as it was said, also when it is false or offensive. A sentence that gives orders to the model is only text.
- Tone is an instruction, and a small model follows it in part.
