# 0010. Video is written by the encoders of each system, with AV1 as the free one

- **Date**: 2026-12-27
- **Phase**: 7
- **Status**: accepted

## Context

A finished video needs an encoder. H.264 and H.265 have patents, and the free programs that write them best are GPL. Every system already has encoders of its own, that
work by the video card, and each one behaves in its own way. What is drawn in the video has to be what was seen in the preview.

## Decision

- **H.264 and H.265 are written by the system**: VideoToolbox on macOS, Media Foundation on Windows, NVENC and VAAPI on Linux, and NVENC on Windows too. Cuebrook ships
  none of its own.
- **AV1 is written by SVT-AV1 and read by dav1d**, on every computer. They are BSD, and the format has no royalties. It is what is left where there is no card.
- **An encoder proves itself** by writing twelve pictures before it is offered. A card that refuses a size, or is busy, gives its place to the next one.
- **The subtitles are drawn by `cuebrook-draw` and given to FFmpeg as a second picture**, through a pipe: only the part of the screen where they fall, at the rate of the
  video. FFmpeg reads the video, puts one over the other and writes. Nothing goes to the disk on the way.
- **What does not change is copied.** With selectable subtitles, or only other tracks of sound, the picture leaves as it came, to the last point.
- **A file only gets its name when it is whole**, never takes the place of another, and a task that would not fit in the disk says so before it starts.
- **VAAPI is in a program of its own.** It needs a library of the system, and a program that needs it does not even start where it is missing.
- **The time and the size are measured, not guessed**: *Watch a finished piece* makes six seconds exactly as the whole, and from them comes what the screen says.

## What was measured

On an Intel Mac, with four threads:

| What | Result |
|---|---|
| Two hours at 640 × 360, subtitles of the whole length, H.265 by the card | 3 min 56 s, with 100 MB of memory |
| Moment where a drawing enters and leaves, in each encoder | Within one picture |
| Picture with selectable subtitles, against the source | The same, point by point |

## Consequences

- On Linux without a card, H.264 is not offered. AV1 is.
- The first use in each session takes a second to try the encoders.
- MP4 carries plain subtitles. MKV carries them with their style.
- NVENC, Media Foundation and VAAPI were not tried on real cards yet: see the known gaps.
