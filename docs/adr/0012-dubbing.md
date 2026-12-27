# 0012. Dubbing speaks with ready voices, and imitates nobody

- **Date**: 2026-12-27
- **Phase**: 8
- **Status**: accepted

## Context

Dubbing needs voices that speak many languages, on any computer, with a licence that lets people use what they make. It also needs each sentence to fit in the time of the
original one.

## Decision

- **Supertonic 3** speaks: 31 languages, ten ready voices, 398 MB, downloaded when a person asks. It runs in `cuebrook-voice`, by ONNX Runtime, that was already there. Its
  own code is not used: the program calls the four models, and the app prepares the text.
- **It is under OpenRAIL-M.** What is made with it can be used, also to sell. It cannot be used to deceive, to harm, or to pass for someone, and people have to be told that it
  was made by a machine. The page of the model says so before the download.
- **No voice of a real person is imitated.** There is no way to give a recording and get its voice. If that ever comes, it is with a recorded consent, in another decision.
- **Every synthetic file says what it is** in its metadata, in the sound and in the video, in words and with the term of the IPTC, `trainedAlgorithmicMedia`. There is no choice
  that turns it off.
- **The model says how long a sentence takes before saying it.** A sentence that does not fit uses the pause after it, and then goes up to 10% faster. More than that is for a
  person to decide: faster, another text only for the dubbing, or longer than the original.
- **The original stays below**, as low as a person wants. With Spleeter, the voice and the music have their own volumes, and the music goes down while someone speaks.
- **Numbers become words** in Portuguese, Spanish and English before they are said. In the other languages, a sentence with numbers is pointed out.

## What was measured

On an Intel Mac, with four threads and eight steps, one sentence in each language. What Whisper large-v3-turbo wrote from the synthetic sound was compared with the text:

| Language | Sound | Time to make it | What was understood |
|---|---|---|---|
| Portuguese | 8.8 s | 1.5 s | Everything but the year 1987, that is why numbers become words |
| English, Russian, Ukrainian, Arabic, Spanish | 2.8 to 3.4 s | 0.6 to 0.7 s | The same text |

## Not chosen

- **Voices of the system.** On macOS, their licence is only for personal use, and Linux has none.
- **Piper, Kokoro and the synthesis of sherpa-onnx.** They need espeak-ng, that is GPL, for most languages.
- **Models that imitate a voice** from some seconds of it. See above.

## Consequences

- The ten voices are the same for everyone. Two projects can sound alike.
- One sentence in each language says that it works, and not how good it is. Nobody who speaks each language has judged it yet: see the known gaps.
