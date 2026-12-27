# Sound treatment

*Audio*, in a file, makes the sound better in a **copy**. The original is never written.

## What is in the sound

*Analyse the sound* measures the peak and the volume, and finds the silences, the speech and the noises: wind, traffic, hum, music, applause and others. It is an estimate.

## Tools

| Tool | What it does |
|---|---|
| Reduce noise | Takes away a steady noise and most of the others, from light to all of it |
| Reduce reverberation | Makes the echo of a room shorter |
| Isolate the voice, and *Track separation* | Voice on one side, music and background on the other, each with its volume. The model is 39 MB, downloaded once |
| Remove silence | Cuts the pauses above a length, and leaves 0.3 s to breathe |
| Normalise volume | For the web, for video platforms or for television |
| Gain, equaliser, speed, pitch, channels | Speed keeps the pitch, and pitch keeps the speed |

Presets fill the tools for common cases, and you can save your own. Drag over the waveform to cut a selection or to save only that stretch, and *Split here* saves two files. The
result is exported as MP3, WAV or FLAC.

## Times stay right

Cuebrook keeps a map between the treated sound and the original. A transcription of the treated copy, with every silence removed, still has the times of the original video, and
so do its subtitles.

## Before the transcription, or not

*Transcribe the treated sound* makes the next transcriptions hear the copy. It helps with music, distance or very low speech. Whisper was trained with noise, and a strong
treatment can also make the text worse: compare the two with *Compare transcripts*.

## Limits

- What the noise covers does not come back.
- The video keeps its original sound. To use the treated one, export it and add it as a track in *Video*, when no time was removed from it.
