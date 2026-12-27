# 0009. Subtitles follow their text, and one drawing serves the preview and the video

- **Date**: 2026-12-27
- **Phase**: 6
- **Status**: accepted

## Context

Subtitles come from a transcript or from a translation, and have limits that a text does not have: letters in a line, letters in a second, time on screen. The
text goes on changing after they are made. What a person sees in the preview has to be what comes out in the video, in any writing, on the three systems.

## Decision

- **Subtitles are a layer of their own, one for each text.** Each language cuts and joins its own without touching the others. They have the history, the undo and
  the states that every text has.
- **The cut looks for the best way through the whole speech**, not for the next place where the line is full. Each possible subtitle has a cost: for parting a
  sentence, an article from its noun or a first name from its surname, for going over a pause, for being fast or short. The way with the lowest sum wins. Passages
  of the same person that follow each other are one speech, so a sentence that the engine cut in the middle is whole again.
- **Each layer remembers a number for every passage it was made from.** When the text changes, only the stretch it touches is made again. Where a person wrote or
  approved, nothing changes until they say so.
- **What came from a file of subtitles stays as its author made it**, with its lines and times, until a person asks to make it again.
- **A fix never changes a word.** Only the time and the lines are automatic.
- **`cuebrook-draw` draws every subtitle**: cosmic-text for the letters and the direction, tiny-skia for the shapes. The window asks for a picture of a moment, and the
  final video will ask for the same one. ASS files get the same look in the words of that format.
- **Archivo and Twemoji go inside the app**, so the two things that every subtitle can have look the same everywhere. The emoji of newer Macs are in a format that only
  the system reads.
- **The video plays in the window, without sound, and follows the position of the sound**, that is played by the core. A video that the window cannot play is shown as small
  pictures, made by FFmpeg while someone looks, and nothing is written on disk.

## What was measured

| What | Result |
|---|---|
| Five languages with the rules of each one | No warning left, no line that ends with an article, no name parted |
| Distance between picture and sound, in the built app on a Mac | 0 ms after a second and a half of playing |
| Video that WebKit does not play (AVI) | The light preview moves, at 12 pictures a second |

## Consequences

- The words that lean on the next one are lists, for fourteen languages. In the others, lines break by punctuation, by pauses and by balance.
- A font without bold is drawn with its nearest weight.
- Going up in the entrance has no equal in ASS without knowing the place of each line, so there it only fades in.
- The light preview does not turn the videos of phones that were recorded on their side until the FFmpeg of phase 7.
