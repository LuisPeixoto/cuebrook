# Phase 8: Speakers, audio, live and dubbing (v0.8.0)

**Goal.** The app hears more: who speaks, what is noise, what is happening right now, and how it would sound in another language.

**Depends on.** Phase 7.

## What ships

- **Speakers found automatically**, with overlaps and interruptions, by a model that needs no account.
- **Audio treatment** on a copy, with a time map that keeps every subtitle in place.
- **Recording** and **live transcription** of microphone and system sound, with translation and floating captions.
- **Comparison** of transcripts and of translations from different models.
- **Dubbing** with synthetic voices that fit the time of the original, always marked as generated.
- **Files with several languages.**

<!-- plan:start -->
## Screens

7 new, 11 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Record audio](../../design/screens/record.webp) | New | Input device, levels, marks and safe recording | ENT-024, ENT-025, AUD-004, AUD-019, VIV-002 |
| [Audio tools](../../design/screens/audio-tools.webp) | Grows | Cleaning, separation, cutting, equaliser and the time map | AUD-001, AUD-002, AUD-003, AUD-004, AUD-005, AUD-006, AUD-007, AUD-008, AUD-010, AUD-011, AUD-012, AUD-013, AUD-014, AUD-015, AUD-016, AUD-017, AUD-019, AUD-020, AUD-022 |
| [New transcription](../../design/screens/new-transcription.webp) | Grows | Speakers and files with several languages | TRS-031, FAL-001, FAL-006 |
| [Speakers](../../design/screens/speakers.webp) | Grows | Automatic diarization, roles, overlaps and interruptions | FAL-001, FAL-002, FAL-003, FAL-005, FAL-006, FAL-007, FAL-008, FAL-009, FAL-010, FAL-011, FAL-013, FAL-014 |
| [Compare transcripts](../../design/screens/compare-transcripts.webp) | New | Two or more results side by side, with their disagreements | TRS-024, MOD-013, DIF-001 |
| [Translation editor](../../design/screens/translation-editor.webp) | Grows | Speakers carried into the translation | FAL-013 |
| [Compare translations](../../design/screens/compare-translations.webp) | Grows | Versions from different models | TRD-029 |
| [Subtitle editor](../../design/screens/subtitle-editor.webp) | Grows | Speakers carried into the subtitles | FAL-013 |
| [Dubbing](../../design/screens/dubbing.webp) | Grows | Synthetic voices, timing, consent and marking | DIF-004, DIF-005, DIF-009, DIF-010 |
| [Export](../../design/screens/export.webp) | Grows | Extracted audio segments | AUD-017 |
| [People and context](../../design/screens/context.webp) | New | Narrator, guests and participants told apart | FAL-008 |
| [Live transcription: setup](../../design/screens/live-setup.webp) | New | Sources, languages, speed and what happens at the end | ENT-024, VIV-001, VIV-002, VIV-003, VIV-004, VIV-006, VIV-007, VIV-008, VIV-014, VIV-016 |
| [Live transcription: session](../../design/screens/live-session.webp) | New | Text and translation as people speak, with safe recording | VIV-004, VIV-005, VIV-006, VIV-007, VIV-008, VIV-010, VIV-011, VIV-012, VIV-013, VIV-015, VIV-017 |
| [Floating captions](../../design/screens/live-captions.webp) | New | Captions over any other app | VIV-009, VIV-012, VIV-015 |
| [Live transcription: end](../../design/screens/live-summary.webp) | New | Second pass with a better model, and the export | VIV-013, VIV-016 |
| [Models](../../design/screens/models.webp) | Grows | Models for speakers and audio | FAL-014 |
| [Performance](../../design/screens/benchmark.webp) | Grows | Models compared side by side | MOD-013 |
| [Warnings and confirmations](../../design/screens/dialogs.webp) | Grows | Consent for a cloned voice | DIF-009 |

## Features

60 requirements.

### Media and audio sources

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| ENT-024 | Capture audio from input devices, where supported | Should | [Record audio](../../design/screens/record.webp), [Live transcription: setup](../../design/screens/live-setup.webp) |
| ENT-025 | Record audio inside the app | Should | [Record audio](../../design/screens/record.webp) |

### Transcription

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TRS-024 | Compare the results of different models | Should | [Compare transcripts](../../design/screens/compare-transcripts.webp) |
| TRS-031 | Handle files with more than one spoken language, marking the language of each segment | Should | [New transcription](../../design/screens/new-transcription.webp) |

### Translation

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TRD-029 | Compare the translations of different models | Should | [Compare translations](../../design/screens/compare-translations.webp) |

### Speakers

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| FAL-001 | Recognise different speakers automatically | Must | [New transcription](../../design/screens/new-transcription.webp), [Speakers](../../design/screens/speakers.webp) |
| FAL-002 | Split the passages by person | Must | [Speakers](../../design/screens/speakers.webp) |
| FAL-003 | Recognise a change of speaker | Must | [Speakers](../../design/screens/speakers.webp) |
| FAL-005 | Label them as speaker 1, speaker 2, speaker 3 and so on | Must | [Speakers](../../design/screens/speakers.webp) |
| FAL-006 | Set the number of speakers by hand | Should | [New transcription](../../design/screens/new-transcription.webp), [Speakers](../../design/screens/speakers.webp) |
| FAL-007 | Tell the interviewer from the interviewee | Should | [Speakers](../../design/screens/speakers.webp) |
| FAL-008 | Tell narrator, guests and participants apart | Should | [Speakers](../../design/screens/speakers.webp), [People and context](../../design/screens/context.webp) |
| FAL-009 | Recognise simultaneous speech | Should | [Speakers](../../design/screens/speakers.webp) |
| FAL-010 | Detect interruptions | Could | [Speakers](../../design/screens/speakers.webp) |
| FAL-011 | Recognise overlapping voices | Should | [Speakers](../../design/screens/speakers.webp) |
| FAL-013 | Keep speakers in the translation and in the subtitles | Must | [Speakers](../../design/screens/speakers.webp), [Translation editor](../../design/screens/translation-editor.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| FAL-014 | Use models made for speaker diarization | Must | [Speakers](../../design/screens/speakers.webp), [Models](../../design/screens/models.webp) |

### Models and providers

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| MOD-013 | Compare accuracy and speed | Should | [Compare transcripts](../../design/screens/compare-transcripts.webp), [Performance](../../design/screens/benchmark.webp) |

### Audio tools

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| AUD-001 | Reduce noise | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-002 | Remove silence | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-003 | Normalise the volume | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-004 | Control the gain | Should | [Record audio](../../design/screens/record.webp), [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-005 | Equalise | Could | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-006 | Convert between stereo and mono | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-007 | Separate voice and music | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-008 | Isolate the voice | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-010 | Detect silence | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-011 | Remove empty passages | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-012 | Recognise noises | Could | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-013 | Reduce reverberation | Could | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-014 | Change the speed | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-015 | Change the pitch | Could | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-016 | Cut and split audio | Should | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-017 | Extract segments | Should | [Audio tools](../../design/screens/audio-tools.webp), [Export](../../design/screens/export.webp) |
| AUD-019 | Measure volume and peaks | Should | [Record audio](../../design/screens/record.webp), [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-020 | Choose whether the treatment is applied before the transcription | Must | [Audio tools](../../design/screens/audio-tools.webp) |
| AUD-022 | Keep a time map between treated and original audio, so subtitles stay in sync after cuts | Must | [Audio tools](../../design/screens/audio-tools.webp) |

### Live transcription

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| VIV-001 | Capture audio from the microphone | Must | [Live transcription: setup](../../design/screens/live-setup.webp) |
| VIV-002 | Choose the input device | Must | [Record audio](../../design/screens/record.webp), [Live transcription: setup](../../design/screens/live-setup.webp) |
| VIV-003 | Capture the sound of the system, where supported | Should | [Live transcription: setup](../../design/screens/live-setup.webp) |
| VIV-004 | Transcribe meetings and interviews live | Must | [Live transcription: setup](../../design/screens/live-setup.webp), [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-005 | Show the text as people speak | Must | [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-006 | Detect the language automatically | Should | [Live transcription: setup](../../design/screens/live-setup.webp), [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-007 | Translate in real time | Should | [Live transcription: setup](../../design/screens/live-setup.webp), [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-008 | Recognise speakers during the capture | Could | [Live transcription: setup](../../design/screens/live-setup.webp), [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-009 | Show subtitles in a window of their own | Should | [Floating captions](../../design/screens/live-captions.webp) |
| VIV-010 | Copy the text while recording | Should | [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-011 | Save the recording automatically | Must | [Live transcription: session](../../design/screens/live-session.webp) |
| VIV-012 | Keep recording while the user works in other apps | Must | [Live transcription: session](../../design/screens/live-session.webp), [Floating captions](../../design/screens/live-captions.webp) |
| VIV-013 | Export the transcript at the end | Must | [Live transcription: session](../../design/screens/live-session.webp), [Live transcription: end](../../design/screens/live-summary.webp) |
| VIV-014 | Set the processing interval | Should | [Live transcription: setup](../../design/screens/live-setup.webp) |
| VIV-015 | Show a permanent indicator while recording | Must | [Live transcription: session](../../design/screens/live-session.webp), [Floating captions](../../design/screens/live-captions.webp) |
| VIV-016 | Transcribe again with a more accurate model when the recording ends | Should | [Live transcription: setup](../../design/screens/live-setup.webp), [Live transcription: end](../../design/screens/live-summary.webp) |
| VIV-017 | Keep the audio already recorded if the app closes unexpectedly | Must | [Live transcription: session](../../design/screens/live-session.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-007 | Test with simultaneous speakers | Must | n/a |

### What sets it apart

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| DIF-001 | Run two or more transcriptions and highlight where they disagree and may be wrong | Should | [Compare transcripts](../../design/screens/compare-transcripts.webp) |
| DIF-004 | Dub with synthetic voices, keeping the timing | Could | [Dubbing](../../design/screens/dubbing.webp) |
| DIF-005 | Choose among different voices for the dubbing | Could | [Dubbing](../../design/screens/dubbing.webp) |
| DIF-009 | Require confirmed consent before cloning a person's voice, if cloning is included | Could | [Dubbing](../../design/screens/dubbing.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| DIF-010 | Mark synthetic audio in the metadata | Could | [Dubbing](../../design/screens/dubbing.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-diarization`: models without an account, measured
2. `feat/diarization`
3. `feat/speaker-roles`
4. `feat/time-map`
5. `feat/audio-treatment`
6. `feat/voice-separation`
7. `feat/audio-tools-screen`
8. `feat/audio-capture`
9. `feat/system-sound`
10. `feat/recording`
11. `feat/live-transcription`
12. `feat/live-translation`
13. `feat/floating-captions`
14. `feat/compare-results`
15. `feat/several-languages`
16. `docs/adr-voices`
17. `feat/dubbing`
18. `feat/voice-consent`
19. `test/simultaneous-speakers`
20. `test/long-recording`: eight hours, with the app killed
21. `docs/guides-live-audio-dubbing`
22. `release/0.8.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | WASAPI loopback; captions above other windows |
| macOS | ScreenCaptureKit from macOS 13, with permission of the system; Apple silicon and Intel |
| Linux | PipeWire monitor; captions above other windows depend on the compositor: X11 and the main Wayland desktops are tested |

## Done when

- An interview is transcribed live, with speakers apart and captions over another app, on the three systems.
- A recording interrupted by a crash keeps everything up to the last second.
- After cuts and silence removal, the subtitles are still in sync with the original video.
- No voice of a real person is cloned without a recorded consent, and every synthetic file says so in its metadata.

## Risks

| Risk | Answer |
|---|---|
| Capture of system sound differs on each system | Proven on each one in the first weeks of the phase, before the screen promises it |
| Recording people without their knowledge | A permanent indicator, and a reminder about consent before starting |
