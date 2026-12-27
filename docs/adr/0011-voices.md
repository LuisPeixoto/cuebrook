# 0011. Voices are heard by a program of their own, over sherpa-onnx

- **Date**: 2026-12-27
- **Phase**: 8
- **Status**: accepted

## Context

Who speaks when, a voice without noise, a voice without music and the noises of a recording each need a model of their own. The known ones ask for Python, a video card
or an account to download. Here they have to work on any computer, with no account and with nothing to install.

## Decision

- **One more program, `cuebrook-voice`**, as the ones of Whisper and of translation (see [0006](0006-engine-process.md)): it takes files, answers with lines of JSON, and
  when it fails the app goes on. It opens no connection.
- **It is made over sherpa-onnx 2.0.4** (Apache-2.0), with the ready libraries of its release, checked by checksum. It is the build **without speech synthesis**, because
  that part links to espeak-ng, which is GPL.
- **Speakers**: pyannote segmentation 3.0 (MIT) finds the turns, also when two people speak at once, and TitaNet small (Apache-2.0) tells the voices apart.
- **Noise**: DPDFNet 2 at 48 kHz (Apache-2.0). **Music**: Spleeter with two stems (MIT). **What else is heard**: CED tiny (weights under Apache-2.0).
- **The small models come with the app**, 23 MB together. TitaNet (40 MB) and Spleeter (39 MB) are in the catalogue, and arrive when a person asks.
- **More than an hour is read hour by hour.** Looking for groups takes memory with the square of the length. The sound of each voice says who is who between one hour and
  the next.
- **The signature of a voice is kept only when a person turns that on**, it stays in this computer and it can be forgotten. It says who someone is, as a fingerprint does.

## What was measured

On an Intel Mac, with four threads. Real recordings are the four test files of sherpa-onnx, from 16 to 56 seconds, where the number of people is known (4, 2, 2 and 2):

| Model of voices | People found, limit 0.6 | People found, limit 0.7 |
|---|---|---|
| **TitaNet small** | **4, 2, 2, 2** | **4, 2, 2, 2** |
| WeSpeaker ResNet34 | 4, 2, 3, 2 | 4, 2, 3, 2 |
| 3D-Speaker CAM++ | 4, 2, 2, 3 | 3, 2, 2, 2 |

Made conversations, with voices of macOS, short turns, some speech at once and the noise of a room. The numbers are the share of the speech that is wrong, and how much of
it went to the wrong person:

| Conversation | TitaNet small, limit 0.6 | WeSpeaker, with the right number given |
|---|---|---|
| Two people, 72 s | 3.8%, 0% | not run |
| Four people, 126 s | 29.4%, 24.0% (found 3) | 25.1%, 19.7% |
| Five people, 135 s | 38.9%, 30.9% (found 4) | 26.1%, 17.8% |

| What | Result |
|---|---|
| Time for the turns | About a tenth of the length of the recording |
| The same recording twice, read in two blocks | The same two people in both |
| Noise of a noisy voice, in the pauses | From -37 dB to below -83 dB, with the voice within 1 dB. With a limit of 12 dB, 12 dB less |
| Delay after the noise is removed | None |
| A tone under a voice, after the voice is isolated | 15 dB lower |

## Not chosen

- **Nemotron 3 Diarization**, of NVIDIA, knows up to eight people and works live. No stable release of sherpa-onnx runs it yet, and the checksum of the nightly build did
  not match the published one, so it was not even tried. It is the first candidate when a release has it.
- **CAM++ and WeSpeaker** missed the number of people in one or two of the four recordings.

## Consequences

- With four people or more, and with voices that are alike, people are joined. The screen lets a person say how many there are and correct who said what, and it shows the
  passages in doubt.
- The recordings where this was measured are few and short. Better numbers need reference recordings with permission: see the known gaps.
- The app grows about 45 MB.
