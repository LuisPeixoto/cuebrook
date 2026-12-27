# 0008. The editor: what left and what entered, a list that draws what is seen, and the sound in the core

- **Date**: 2026-12-27
- **Phase**: 5
- **Status**: accepted

## Context

Reviewing has to be faster than typing, for hours of speech, and no change can be lost. Three questions had more than one good answer: how a change is recorded,
how a transcript of four hours is drawn, and who plays the sound.

## Decision

- **A change is the passages that left and the ones that entered.** Every action, from one letter to a replacement in a whole project, is the same operation in
  the database, inside one transaction. Undoing is doing it the other way round. The text of any moment is found by walking the changes back, so the history needs
  no copies. The last 5,000 changes of each text are kept.
- **The transcript that the engine made is never in this list.** It stays in its own table, and is the first version of the history.
- **What is typed is saved after a pause of two and a half seconds**, when the person leaves the field, and before any other change of the same passage.
- **Only the rows on screen exist.** Each word is a button, and four hours have some 40,000 of them. The height of a row is a guess until it is drawn once.
- **Playback is in Rust**: the light copy is read by Symphonia, stretched without changing the voice, and sent to the sound card by cpal. The webviews of the three
  systems differ in codecs, in precision and in how they seek. The interface receives only the position.
- **Words are aligned again in two ways.** After an edit, the words that stayed keep their time, and the new ones share the room between them. When a person asks,
  the engine hears the passage again, and only the times are used.
- **Documents carry their own letters.** cosmic-text chooses the fonts and the direction, and krilla writes them in the PDF.

## What was measured

On an Intel Mac, with the light copy of a recording:

| What | Result |
|---|---|
| Moment where the sound starts | Exact, to the sample |
| From the click to the sound, card already open | 20 ms |
| From the click to the sound, first one after half a minute of silence | 218 ms. The system takes that long to open the card |
| Four hours, 4,200 passages, scrolling in the engine of Chrome | 60 frames per second, 35 rows drawn |
| 1,500 changes of every kind, chosen by chance and undone one by one | The text of the start, to the letter |

## Consequences

- The first click after a silence is over the goal of 100 ms. Keeping the card always open would drain the battery of a laptop, so it is open for thirty seconds
  after each sound.
- Linux needs the headers of ALSA to build. PipeWire and PulseAudio answer through it.
- The history of a passage that was replaced in many files is one change in each file, and is undone in each one.
