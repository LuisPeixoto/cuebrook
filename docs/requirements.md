# Requirements

534 requirements in 24 groups. **Must** is needed to call the phase finished; **Should** belongs to the phase and may be late without stopping
the release; **Could** enters if there is time. The table is written from `docs/plan/requirements.json`.

## Goals that can be measured

These are first targets. Phase 3 confirms them on a reference computer, and a change is written down with its reason.

| Quality | Target |
|---|---|
| Response of the interface | 100 ms for common actions, also while a task runs |
| Opening | Start screen usable in 3 s |
| Memory with long files | Within 10% between 10 minutes and 4 hours of media |
| Speed of transcription | Faster than real time with the suggested model |
| Recovery | At most 30 s of processed work and 5 s of edits lost in a crash |
| Long transcripts | 4 hours of text scroll at 60 frames per second |
| Subtitles | At most one frame between preview and exported video |
| Privacy | No connection at all in strict offline mode |
| Secrets | No key and no speech in logs, database or reports |
| Originals | Same checksum before and after use |
| Accessibility | WCAG 2.2, level AA, on the main screens |
| Stability | 24 hours of batch work with no crash and no leak |

<!-- plan:start -->
## Platform and architecture

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| PLT-001 | Build the app with Rust + Tauri, and the interface with React + TypeScript | Must | [1](phases/01-design-system.md) | [About and licences](../design/screens/settings-about.webp) |
| PLT-002 | Offer a modern, elegant, responsive and professional interface | Must | [1](phases/01-design-system.md) | [Component gallery](../design/screens/component-gallery.webp), [Settings: general and appearance](../design/screens/settings-general.webp) |
| PLT-003 | Run on Windows 10 and 11 | Must | [1](phases/01-design-system.md) | [Settings: performance](../design/screens/settings-performance.webp), [Install](../design/screens/install.webp) |
| PLT-004 | Run on macOS with Apple silicon | Must | [1](phases/01-design-system.md) | [Settings: performance](../design/screens/settings-performance.webp), [Install](../design/screens/install.webp) |
| PLT-005 | Run on macOS with Intel, where technically possible | Should | [10](phases/10-ecosystem.md) | [Settings: performance](../design/screens/settings-performance.webp), [Install](../design/screens/install.webp) |
| PLT-006 | Run on the main Linux distributions | Must | [1](phases/01-design-system.md) | [Settings: performance](../design/screens/settings-performance.webp), [Install](../design/screens/install.webp) |
| PLT-007 | Keep a modular architecture, ready for new models, providers and features | Must | [2](phases/02-foundation.md) | [Models](../design/screens/models.webp), [Plugins](../design/screens/plugins.webp) |
| PLT-008 | Run heavy processing in Rust, without blocking the interface | Must | [2](phases/02-foundation.md) | [Settings: performance](../design/screens/settings-performance.webp) |
| PLT-009 | Keep interface and core talking efficiently, with progress events and no raw media crossing over | Must | [2](phases/02-foundation.md) | [Settings: diagnostics](../design/screens/settings-diagnostics.webp) |
| PLT-010 | Process in parallel, with smart task management | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| PLT-011 | Allow several processing workers within the resources available | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| PLT-012 | Keep projects, settings, models and history on the computer | Must | [2](phases/02-foundation.md) | [Settings: general and appearance](../design/screens/settings-general.webp), [Backup and sharing](../design/screens/backup.webp) |
| PLT-013 | Update the app and its components independently | Should | [10](phases/10-ecosystem.md) | [Settings: updates](../design/screens/settings-updates.webp) |
| PLT-014 | Keep detailed logs, with diagnosis and recovery from errors | Must | [2](phases/02-foundation.md) | [Settings: diagnostics](../design/screens/settings-diagnostics.webp) |
| PLT-015 | Use a local database (SQLite) for projects and metadata | Must | [2](phases/02-foundation.md) | [Settings: diagnostics](../design/screens/settings-diagnostics.webp) |
| PLT-016 | Work fully offline in everything that uses local models | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| PLT-017 | Define one internal contract for transcription, met by Whisper, Faster-Whisper and external APIs | Must | [3](phases/03-transcription.md) | [About and licences](../design/screens/settings-about.webp) |
| PLT-018 | Define one internal contract for translation, met by local models and external APIs | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [About and licences](../design/screens/settings-about.webp) |
| PLT-019 | Version the database schema and migrate old projects without loss | Must | [2](phases/02-foundation.md) | [Backup and sharing](../design/screens/backup.webp), [Settings: diagnostics](../design/screens/settings-diagnostics.webp) |
| PLT-020 | Allow several audio tracks in the data model from the start, so dubbing needs no rework | Must | [2](phases/02-foundation.md) | [Project](../design/screens/project.webp) |

## Media and audio sources

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| ENT-001 | Accept MP3 audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-002 | Accept WAV audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-003 | Accept FLAC audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-004 | Accept AAC audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-005 | Accept M4A audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-006 | Accept OGG audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-007 | Accept OPUS audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-008 | Accept WMA audio | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-009 | Accept AIFF audio | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-010 | Accept MP4 video | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-011 | Accept MKV video | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-012 | Accept MOV video | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-013 | Accept AVI video | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-014 | Accept WebM video | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-015 | Accept MPEG video | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-016 | Accept M4V video | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-017 | Accept TS video | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-018 | Extract the audio of videos automatically | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-019 | Import several files at once | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-020 | Drag and drop files onto the interface | Must | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp), [Empty project](../design/screens/empty-project.webp), [Import media](../design/screens/import-media.webp) |
| ENT-021 | Import whole folders | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-022 | Transcribe audio alone, with no video needed | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| ENT-023 | Transcribe videos and keep the original file | Must | [3](phases/03-transcription.md) | [Project](../design/screens/project.webp) |
| ENT-024 | Capture audio from input devices, where supported | Should | [8](phases/08-advanced.md) | [Record audio](../design/screens/record.webp), [Live transcription: setup](../design/screens/live-setup.webp) |
| ENT-025 | Record audio inside the app | Should | [8](phases/08-advanced.md) | [Record audio](../design/screens/record.webp) |
| ENT-026 | Import recordings made with microphones and recorders | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-027 | Stream large files instead of loading them whole into memory | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-028 | Detect format, duration, sample rate, channels and other properties of the audio | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-029 | Say clearly when a file is damaged, protected or has no audio track | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| ENT-030 | Let the user pick the audio track when a video has more than one | Should | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| ENT-031 | Notice when a source file was moved or deleted, and let the user find it again | Should | [2](phases/02-foundation.md) | [Project](../design/screens/project.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |

## Transcription

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| TRS-001 | Transcribe with Whisper models | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| TRS-002 | Transcribe with Faster-Whisper | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| TRS-003 | Transcribe with whisper.cpp | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| TRS-004 | Transcribe with Distil-Whisper | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| TRS-005 | Allow other compatible models to be added later | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| TRS-006 | Support the OpenAI API | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp) |
| TRS-007 | Support Deepgram | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp) |
| TRS-008 | Support Google Speech-to-Text | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp) |
| TRS-009 | Support AssemblyAI | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp) |
| TRS-010 | Accept other compatible services by API | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp) |
| TRS-011 | Choose the transcription model by hand | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-012 | Choose the size of the model | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| TRS-013 | Detect the spoken language automatically | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-014 | Set the language by hand | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-015 | Transcribe in dozens of languages | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-016 | Recognise speech with different accents | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-017 | Keep punctuation and sentence structure | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-018 | Give a timestamp to each segment | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Transcript editor](../design/screens/transcript-editor.webp) |
| TRS-019 | Transcribe long files | Must | [3](phases/03-transcription.md) | [Import media](../design/screens/import-media.webp), [New transcription](../design/screens/new-transcription.webp) |
| TRS-020 | Offer levels of accuracy and speed | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-021 | Process on CPU or GPU, where supported | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-022 | Use hardware acceleration | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-023 | Adjust the inference parameters | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-024 | Compare the results of different models | Should | [8](phases/08-advanced.md) | [Compare transcripts](../design/screens/compare-transcripts.webp) |
| TRS-025 | Transcribe one passage again, without repeating the whole file | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| TRS-026 | Show progress in real time | Must | [3](phases/03-transcription.md) | [Transcription in progress](../design/screens/transcription-progress.webp) |
| TRS-027 | Cancel, pause and resume tasks, where technically possible | Must | [3](phases/03-transcription.md) | [Transcription in progress](../design/screens/transcription-progress.webp) |
| TRS-028 | Give a timestamp and a confidence to each word, the base of the synced editor and of dynamic subtitles | Must | [3](phases/03-transcription.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| TRS-029 | Reduce invented text in silence and music, by detecting speech before inference | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| TRS-030 | Flag repeated loops and suspicious passages in the output of the model | Should | [3](phases/03-transcription.md) | [Transcription in progress](../design/screens/transcription-progress.webp) |
| TRS-031 | Handle files with more than one spoken language, marking the language of each segment | Should | [8](phases/08-advanced.md) | [New transcription](../design/screens/new-transcription.webp) |

## Translation

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| TRD-001 | Translate with free models that run locally | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp) |
| TRD-002 | Use translation models from Hugging Face | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Models](../design/screens/models.webp) |
| TRD-003 | Offer NLLB, with a notice of its non-commercial licence | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Models](../design/screens/models.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| TRD-004 | Offer MADLAD-400 | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Models](../design/screens/models.webp) |
| TRD-005 | Offer SeamlessM4T, with a notice of its non-commercial licence | Could | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Models](../design/screens/models.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| TRD-006 | Support the OpenAI APIs | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Providers](../design/screens/providers.webp) |
| TRD-007 | Support the Google APIs | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Providers](../design/screens/providers.webp) |
| TRD-008 | Support the DeepL API | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Providers](../design/screens/providers.webp) |
| TRD-009 | Accept other compatible providers | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Providers](../design/screens/providers.webp) |
| TRD-010 | Translate the whole transcript | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp) |
| TRD-011 | Translate audio straight into another language, when the model allows it | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp) |
| TRD-012 | Keep the original timestamps in the translation | Must | [4](phases/04-translation.md) | [Open subtitles](../design/screens/import-subtitles.webp), [Translation editor](../design/screens/translation-editor.webp) |
| TRD-013 | Translate between many languages | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Languages](../design/screens/languages.webp) |
| TRD-014 | Translate into Brazilian Portuguese | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp) |
| TRD-015 | Tell Brazilian Portuguese from European Portuguese | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp) |
| TRD-016 | Translate in context, looking at the sentences before and after | Must | [4](phases/04-translation.md) | [Translation editor](../design/screens/translation-editor.webp) |
| TRD-017 | Keep the names of people, companies, organisations, cities and countries | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp), [Glossaries](../design/screens/glossaries.webp) |
| TRD-018 | Keep technical terms and specific expressions | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp), [Glossaries](../design/screens/glossaries.webp) |
| TRD-019 | Choose a formal, informal, technical or natural translation | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp) |
| TRD-020 | Set how literal the translation is | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp) |
| TRD-021 | Fix inconsistent translations | Should | [9](phases/09-contextual-intelligence.md) | [Compare translations](../design/screens/compare-translations.webp) |
| TRD-022 | Review grammar automatically | Should | [9](phases/09-contextual-intelligence.md) | [Compare translations](../design/screens/compare-translations.webp) |
| TRD-023 | Compare the original text with the translation | Must | [4](phases/04-translation.md) | [Translation editor](../design/screens/translation-editor.webp), [Compare translations](../design/screens/compare-translations.webp) |
| TRD-024 | Translate only the selected passages | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp) |
| TRD-025 | Keep terms consistent across the whole project | Must | [4](phases/04-translation.md) | [Project settings](../design/screens/project-settings.webp), [New translation](../design/screens/new-translation.webp), [Glossaries](../design/screens/glossaries.webp) |
| TRD-026 | Use custom glossaries | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Glossaries](../design/screens/glossaries.webp) |
| TRD-027 | Recognise idioms and adapt them to the target language | Should | [9](phases/09-contextual-intelligence.md) | [Translation editor](../design/screens/translation-editor.webp) |
| TRD-028 | Keep several translations of the same content | Should | [4](phases/04-translation.md) | [Translation editor](../design/screens/translation-editor.webp), [Languages](../design/screens/languages.webp) |
| TRD-029 | Compare the translations of different models | Should | [8](phases/08-advanced.md) | [Compare translations](../design/screens/compare-translations.webp) |
| TRD-030 | Avoid literal translation that changes the meaning, the intent or the terms of the speaker | Must | [4](phases/04-translation.md) | [Translation editor](../design/screens/translation-editor.webp) |
| TRD-031 | Mark a translation as outdated when its original passage was edited afterwards | Must | [4](phases/04-translation.md) | [Translation editor](../design/screens/translation-editor.webp) |
| TRD-032 | Lock reviewed segments, so a new translation does not overwrite them | Should | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Translation editor](../design/screens/translation-editor.webp) |

## Speakers

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| FAL-001 | Recognise different speakers automatically | Must | [8](phases/08-advanced.md) | [New transcription](../design/screens/new-transcription.webp), [Speakers](../design/screens/speakers.webp) |
| FAL-002 | Split the passages by person | Must | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-003 | Recognise a change of speaker | Must | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-004 | Give speakers custom names | Must | [5](phases/05-editor.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-005 | Label them as speaker 1, speaker 2, speaker 3 and so on | Must | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-006 | Set the number of speakers by hand | Should | [8](phases/08-advanced.md) | [New transcription](../design/screens/new-transcription.webp), [Speakers](../design/screens/speakers.webp) |
| FAL-007 | Tell the interviewer from the interviewee | Should | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-008 | Tell narrator, guests and participants apart | Should | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp), [People and context](../design/screens/context.webp) |
| FAL-009 | Recognise simultaneous speech | Should | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-010 | Detect interruptions | Could | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-011 | Recognise overlapping voices | Should | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-012 | Correct speakers by hand | Must | [5](phases/05-editor.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-013 | Keep speakers in the translation and in the subtitles | Must | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp), [Translation editor](../design/screens/translation-editor.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| FAL-014 | Use models made for speaker diarization | Must | [8](phases/08-advanced.md) | [Speakers](../design/screens/speakers.webp), [Models](../design/screens/models.webp) |
| FAL-015 | Give each speaker a colour | Must | [5](phases/05-editor.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-016 | Merge two speakers, or split one into two | Must | [5](phases/05-editor.md) | [Speakers](../design/screens/speakers.webp) |
| FAL-017 | Recognise the same speaker in different files of a project, only when turned on, with a voice signature kept locally | Could | [9](phases/09-contextual-intelligence.md) | [Speakers](../design/screens/speakers.webp) |

## Transcript editor

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| EDT-001 | Edit any word or sentence | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-002 | Correct recognition errors | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-003 | Insert and remove words | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-004 | Split sentences | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-005 | Join segments | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-006 | Adjust timestamps by hand | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-007 | Edit the names of speakers | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Speakers](../design/screens/speakers.webp) |
| EDT-008 | Change the punctuation | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-009 | Mark uncertain words | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-010 | Highlight passages with low confidence | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-011 | Play the audio of each segment | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-012 | Play a specific word or sentence | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-013 | Move between segments with the keyboard | Must | [5](phases/05-editor.md) | [Editor in a small window](../design/screens/small-window.webp), [Transcript editor](../design/screens/transcript-editor.webp), [Settings: shortcuts](../design/screens/settings-shortcuts.webp) |
| EDT-014 | Undo and redo changes | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-015 | Keep a full history of changes | Should | [5](phases/05-editor.md) | [Edit history](../design/screens/edit-history.webp) |
| EDT-016 | Save automatically | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-017 | Search the text | Must | [5](phases/05-editor.md) | [Find, replace and filter](../design/screens/find-replace.webp), [Library](../design/screens/library.webp) |
| EDT-018 | Replace words in bulk | Must | [5](phases/05-editor.md) | [Find, replace and filter](../design/screens/find-replace.webp) |
| EDT-019 | Find every occurrence of a term | Must | [5](phases/05-editor.md) | [Find, replace and filter](../design/screens/find-replace.webp) |
| EDT-020 | Filter by speaker | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Speakers](../design/screens/speakers.webp) |
| EDT-021 | Filter by language | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-022 | Export only the selected passages | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Export](../design/screens/export.webp) |
| EDT-023 | Click a word and hear its audio | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-024 | Play the selected passage automatically | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-025 | Follow the text while the audio plays | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-026 | Highlight the word being spoken | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-027 | Move the playback position on the timeline | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-028 | Zoom the waveform | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-029 | Keep the original text and the translation in sync | Must | [5](phases/05-editor.md) | [Translation editor](../design/screens/translation-editor.webp) |
| EDT-030 | Edit the original and the translation side by side | Must | [5](phases/05-editor.md) | [Translation editor](../design/screens/translation-editor.webp) |
| EDT-031 | Align the times of the words again after the text is edited | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| EDT-032 | Mark each segment as pending, reviewed or approved | Should | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |

## Subtitles

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| LEG-001 | Create subtitles from the transcript | Must | [6](phases/06-subtitles.md) | [New transcription](../design/screens/new-transcription.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-002 | Create translated subtitles | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-003 | Create bilingual subtitles | Should | [6](phases/06-subtitles.md) | [Video](../design/screens/video-export.webp) |
| LEG-004 | Create subtitles by speaker | Should | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-005 | Create word-by-word subtitles | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-006 | Create subtitles that highlight the current word | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-007 | Split very long sentences automatically | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-008 | Adjust the time on screen | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-009 | Recognise pauses | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-010 | Avoid subtitles too fast to read | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp), [Quality check](../design/screens/subtitle-quality.webp) |
| LEG-011 | Avoid overlapping subtitles | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp), [Quality check](../design/screens/subtitle-quality.webp) |
| LEG-012 | Fit the number of characters per line automatically | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-013 | Control the number of lines | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-014 | Set the minimum and maximum duration | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-015 | Set the gap between subtitles | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-016 | Sync with the audio automatically | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| LEG-017 | Choose the font | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-018 | Choose the size | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-019 | Choose the colour | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-020 | Apply bold | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-021 | Apply italics | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-022 | Set the outline | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-023 | Set the shadow | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-024 | Set the background | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-025 | Set the opacity | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-026 | Set the position | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-027 | Set the alignment | Must | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-028 | Set the spacing | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-029 | Set the margins | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-030 | Apply animations | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-031 | Highlight word by word | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-032 | Use a different colour for each speaker | Should | [6](phases/06-subtitles.md) | [Speakers](../design/screens/speakers.webp), [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-033 | Offer ready-made visual styles | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-034 | Save custom styles | Must | [6](phases/06-subtitles.md) | [Settings: general and appearance](../design/screens/settings-general.webp), [Subtitle style](../design/screens/subtitle-style.webp) |
| LEG-035 | Export SRT | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| LEG-036 | Export VTT | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| LEG-037 | Export ASS | Must | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| LEG-038 | Export SSA | Should | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| LEG-039 | Export TXT | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| LEG-040 | Export CSV | Should | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| LEG-041 | Export JSON | Should | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| LEG-042 | Export SBV | Could | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| LEG-043 | Import existing SRT, VTT and ASS subtitles, to review or translate | Must | [6](phases/06-subtitles.md) | [Open subtitles](../design/screens/import-subtitles.webp) |
| LEG-044 | Check quality before exporting: reading speed, lines, duration, gaps and overlaps | Should | [6](phases/06-subtitles.md) | [Quality check](../design/screens/subtitle-quality.webp) |
| LEG-045 | Break lines by meaning, never parting an article from its noun or a first name from its surname | Should | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp), [Quality check](../design/screens/subtitle-quality.webp) |
| LEG-046 | Support right-to-left writing and languages without spaces between words | Should | [6](phases/06-subtitles.md) | [Languages](../design/screens/languages.webp) |

## Video and rendering

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| VID-001 | Import a video and create its subtitles automatically | Must | [7](phases/07-video.md) | [New transcription](../design/screens/new-transcription.webp), [Video](../design/screens/video-export.webp) |
| VID-002 | Watch the video inside the app | Must | [6](phases/06-subtitles.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Subtitle editor](../design/screens/subtitle-editor.webp), [Video](../design/screens/video-export.webp) |
| VID-003 | Play, pause and move forward | Must | [6](phases/06-subtitles.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| VID-004 | Move frame by frame | Should | [7](phases/07-video.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| VID-005 | Show the timeline | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp), [Video](../design/screens/video-export.webp) |
| VID-006 | Show the waveform of the audio | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| VID-007 | Add subtitles to the video | Must | [7](phases/07-video.md) | [Subtitle editor](../design/screens/subtitle-editor.webp), [Video](../design/screens/video-export.webp) |
| VID-008 | Burn subtitles into the picture (hardcoded) | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |
| VID-009 | Create videos with selectable subtitles (soft subtitles) | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |
| VID-010 | Replace the audio track | Should | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp), [Dubbing](../design/screens/dubbing.webp) |
| VID-011 | Create a translated copy of the video | Should | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp), [Dubbing](../design/screens/dubbing.webp) |
| VID-012 | Keep the original audio | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp), [Dubbing](../design/screens/dubbing.webp) |
| VID-013 | Add subtitle tracks in several languages | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |
| VID-014 | Export only the video with subtitles | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp), [Export](../design/screens/export.webp) |
| VID-015 | Export the extracted audio | Must | [7](phases/07-video.md) | [Export](../design/screens/export.webp) |
| VID-016 | Keep the original resolution and aspect ratio | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |
| VID-017 | Set frame rate, bitrate, codec and quality | Should | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |
| VID-018 | Use hardware acceleration when rendering | Must | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |
| VID-019 | Preview the result before exporting | Must | [7](phases/07-video.md) | [Subtitle style](../design/screens/subtitle-style.webp), [Video](../design/screens/video-export.webp) |
| VID-020 | Process videos in batches | Should | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp), [Tasks](../design/screens/tasks.webp) |
| VID-021 | Use FFmpeg to extract, convert, edit tracks and render | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| VID-022 | Make the subtitle look the same in the preview and in the exported video | Must | [7](phases/07-video.md) | [Subtitle style](../design/screens/subtitle-style.webp), [Video](../design/screens/video-export.webp) |
| VID-023 | Create a light preview (proxy) when the system cannot play the original codec | Should | [7](phases/07-video.md) | [Import media](../design/screens/import-media.webp) |
| VID-024 | Copy the video without encoding it again when only the subtitle tracks change | Should | [7](phases/07-video.md) | [Video](../design/screens/video-export.webp) |

## Models and providers

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| MOD-001 | Show a catalogue of the models available | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp) |
| MOD-002 | Offer free and open-source models | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Models](../design/screens/models.webp) |
| MOD-003 | Download models inside the app | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Models](../design/screens/models.webp) |
| MOD-004 | Install and remove models | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-005 | Update models | Should | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Settings: updates](../design/screens/settings-updates.webp) |
| MOD-006 | Check the integrity of the files | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-007 | Show the size of the models | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-008 | Show the languages they support | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-009 | Show the hardware they need | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-010 | Show whether they work on CPU and GPU | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-011 | Choose the default model | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| MOD-012 | Test the performance | Should | [3](phases/03-transcription.md) | [Performance](../design/screens/benchmark.webp) |
| MOD-013 | Compare accuracy and speed | Should | [8](phases/08-advanced.md) | [Compare transcripts](../design/screens/compare-transcripts.webp), [Performance](../design/screens/benchmark.webp) |
| MOD-014 | Manage versions | Should | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp) |
| MOD-015 | Resume interrupted downloads | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp) |
| MOD-016 | Choose the folder where models are kept | Should | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp) |
| MOD-017 | Import models by hand | Should | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp) |
| MOD-018 | Detect models already installed | Should | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Models](../design/screens/models.webp) |
| MOD-019 | Check the free disk space | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| MOD-020 | Add API keys | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| MOD-021 | Store the keys safely | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| MOD-022 | Configure each provider on its own | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| MOD-023 | Choose among the models of each API | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| MOD-024 | Test the connection | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| MOD-025 | Show limits and costs, when the provider reports them | Should | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| MOD-026 | Track usage | Should | [4](phases/04-translation.md) | [Providers](../design/screens/providers.webp), [Notifications](../design/screens/notifications.webp) |
| MOD-027 | Set spending limits | Should | [4](phases/04-translation.md) | [Providers](../design/screens/providers.webp) |
| MOD-028 | Switch between providers automatically, when configured | Could | [4](phases/04-translation.md) | [Providers](../design/screens/providers.webp) |
| MOD-029 | Use different providers for transcription, translation and review | Must | [4](phases/04-translation.md) | [Project settings](../design/screens/project-settings.webp), [Compare translations](../design/screens/compare-translations.webp), [Providers](../design/screens/providers.webp) |
| MOD-030 | Never require an API key for the free local features | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp) |
| MOD-031 | Show the licence of each model, and warn when it forbids commercial use | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp), [Model details](../design/screens/model-details.webp), [About and licences](../design/screens/settings-about.webp) |
| MOD-032 | Show the estimated cost before sending a file to a paid API, when the price is known | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |

## Tasks

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| TAR-001 | Keep a processing queue | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| TAR-002 | Accept several files in the queue | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| TAR-003 | Process in batches | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| TAR-004 | Give tasks a priority | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| TAR-005 | Pause and resume tasks | Must | [3](phases/03-transcription.md) | [Transcription in progress](../design/screens/transcription-progress.webp), [Tasks](../design/screens/tasks.webp) |
| TAR-006 | Cancel tasks one by one | Must | [3](phases/03-transcription.md) | [Transcription in progress](../design/screens/transcription-progress.webp), [Tasks](../design/screens/tasks.webp) |
| TAR-007 | Run failed tasks again | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Notifications](../design/screens/notifications.webp) |
| TAR-008 | Set automatic retries | Should | [3](phases/03-transcription.md) | [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-009 | Keep a history of runs | Should | [3](phases/03-transcription.md) | [History](../design/screens/history.webp) |
| TAR-010 | Show the progress of each task and of the whole queue | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp), [Transcription in progress](../design/screens/transcription-progress.webp), [Tasks](../design/screens/tasks.webp), [Notifications](../design/screens/notifications.webp) |
| TAR-011 | Estimate the time left | Should | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp), [Transcription in progress](../design/screens/transcription-progress.webp), [Tasks](../design/screens/tasks.webp) |
| TAR-012 | Watch the CPU | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-013 | Watch the memory | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-014 | Watch the GPU | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-015 | Watch the video memory | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-016 | Watch the disk space | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| TAR-017 | Limit the use of resources | Should | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-018 | Control how many tasks run at once | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| TAR-019 | Prevent crashes from lack of memory | Must | [3](phases/03-transcription.md) | [Settings: performance](../design/screens/settings-performance.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| TAR-020 | Recover tasks after an unexpected exit | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp) |
| TAR-021 | Save results as they arrive | Must | [3](phases/03-transcription.md) | [Transcription in progress](../design/screens/transcription-progress.webp), [Tasks](../design/screens/tasks.webp) |
| TAR-022 | Chain steps: import, transcribe, translate, subtitle and export in one task | Should | [4](phases/04-translation.md) | [New transcription](../design/screens/new-transcription.webp), [Tasks](../design/screens/tasks.webp) |
| TAR-023 | Keep the computer awake while processing, if the user allows it | Should | [4](phases/04-translation.md) | [Settings: performance](../design/screens/settings-performance.webp) |

## Audio tools

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| AUD-001 | Reduce noise | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-002 | Remove silence | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-003 | Normalise the volume | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-004 | Control the gain | Should | [8](phases/08-advanced.md) | [Record audio](../design/screens/record.webp), [Audio tools](../design/screens/audio-tools.webp) |
| AUD-005 | Equalise | Could | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-006 | Convert between stereo and mono | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-007 | Separate voice and music | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-008 | Isolate the voice | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-009 | Detect speech | Must | [3](phases/03-transcription.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-010 | Detect silence | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-011 | Remove empty passages | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-012 | Recognise noises | Could | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-013 | Reduce reverberation | Could | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-014 | Change the speed | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-015 | Change the pitch | Could | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-016 | Cut and split audio | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-017 | Extract segments | Should | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp), [Export](../design/screens/export.webp) |
| AUD-018 | Show the waveform | Must | [5](phases/05-editor.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-019 | Measure volume and peaks | Should | [8](phases/08-advanced.md) | [Record audio](../design/screens/record.webp), [Audio tools](../design/screens/audio-tools.webp) |
| AUD-020 | Choose whether the treatment is applied before the transcription | Must | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |
| AUD-021 | Always keep the original file | Must | [2](phases/02-foundation.md) | [Audio tools](../design/screens/audio-tools.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| AUD-022 | Keep a time map between treated and original audio, so subtitles stay in sync after cuts | Must | [8](phases/08-advanced.md) | [Audio tools](../design/screens/audio-tools.webp) |

## Geopolitics, politics and journalism

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| GEO-001 | Offer a glossary of countries, cities and regions | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp) |
| GEO-002 | Recognise the names of presidents, ministers and officials | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-003 | Recognise international organisations | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-004 | Recognise political parties | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-005 | Recognise government institutions | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-006 | Recognise military and diplomatic names | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-007 | Keep foreign proper names | Must | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp) |
| GEO-008 | Keep a custom dictionary of geopolitical terms | Must | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp) |
| GEO-009 | Recognise acronyms and initials | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-010 | Correct misheard names by their context | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp), [People and context](../design/screens/context.webp) |
| GEO-011 | Recognise economic, military and diplomatic terms | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-012 | Accept a specialised vocabulary for each project | Must | [9](phases/09-contextual-intelligence.md) | [Project settings](../design/screens/project-settings.webp), [Glossaries](../design/screens/glossaries.webp) |
| GEO-013 | Recognise quotes and statements | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp), [People and context](../design/screens/context.webp) |
| GEO-014 | Mark questions and answers in interviews | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp), [People and context](../design/screens/context.webp) |
| GEO-015 | Tell narration, commentary and direct speech apart | Could | [9](phases/09-contextual-intelligence.md) | [People and context](../design/screens/context.webp) |
| GEO-016 | Use the contextual glossary to reduce errors in recognition and translation | Must | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp), [People and context](../design/screens/context.webp) |
| GEO-017 | Never change the content to fit a political interpretation | Must | [3](phases/03-transcription.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| GEO-018 | Show every name correction as a traceable suggestion, with the original term visible | Must | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp), [People and context](../design/screens/context.webp) |
| GEO-019 | Record the date and the source of offices in the glossary, because officials change | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp) |
| GEO-020 | Set the preferred spelling of transliterated names, such as Zelensky or Zelenskyy | Should | [9](phases/09-contextual-intelligence.md) | [Glossaries](../design/screens/glossaries.webp) |

## AI post-processing

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| IAP-001 | Correct grammar | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-002 | Improve punctuation | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-003 | Correct misrecognised words | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-004 | Recognise incomplete sentences | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-005 | Remove filler words, only when asked | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-006 | Remove repetitions, keeping the original | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-007 | Organise the text into paragraphs | Should | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-008 | Write summaries | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-009 | Suggest titles | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-010 | Create chapters by subject | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-011 | Recognise the main topics | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-012 | Write meeting minutes | Could | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp), [Live transcription: end](../design/screens/live-summary.webp) |
| IAP-013 | Create notes and remarks | Could | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-014 | Extract quotes | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-015 | Recognise questions and answers | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |
| IAP-016 | Keep a verbatim version and a reviewed version | Should | [9](phases/09-contextual-intelligence.md) | [Edit history](../design/screens/edit-history.webp), [AI review](../design/screens/ai-review.webp) |
| IAP-017 | Compare the text before and after the review | Must | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-018 | Work in a separate layer, never overwriting the original transcript | Must | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-019 | Let the user accept or reject each change the AI proposes | Must | [9](phases/09-contextual-intelligence.md) | [AI review](../design/screens/ai-review.webp) |
| IAP-020 | Run post-processing with a local language model, besides APIs | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp), [AI review](../design/screens/ai-review.webp) |
| IAP-021 | Link each summary, topic and quote to the audio it came from | Should | [9](phases/09-contextual-intelligence.md) | [Analysis](../design/screens/analysis.webp) |

## Multilingual projects

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| MUL-001 | Keep a translation, subtitles and an export file for each language | Must | [4](phases/04-translation.md) | [Project](../design/screens/project.webp), [Languages](../design/screens/languages.webp) |
| MUL-002 | Translate into several languages in one task | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Languages](../design/screens/languages.webp) |
| MUL-003 | Keep timestamps across languages | Must | [4](phases/04-translation.md) | [Open subtitles](../design/screens/import-subtitles.webp), [Translation editor](../design/screens/translation-editor.webp), [Languages](../design/screens/languages.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| MUL-004 | Export each language on its own | Must | [6](phases/06-subtitles.md) | [Languages](../design/screens/languages.webp), [Export](../design/screens/export.webp) |
| MUL-005 | Export every translation in one batch | Must | [6](phases/06-subtitles.md) | [Languages](../design/screens/languages.webp), [Export](../design/screens/export.webp) |
| MUL-006 | Compare versions across languages | Should | [6](phases/06-subtitles.md) | [Languages](../design/screens/languages.webp) |
| MUL-007 | Sync the subtitles automatically | Must | [6](phases/06-subtitles.md) | [Languages](../design/screens/languages.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| MUL-008 | Share the glossary between translations | Must | [4](phases/04-translation.md) | [New translation](../design/screens/new-translation.webp), [Languages](../design/screens/languages.webp), [Glossaries](../design/screens/glossaries.webp) |
| MUL-009 | Let one language split or join subtitles without changing the others | Should | [6](phases/06-subtitles.md) | [Languages](../design/screens/languages.webp), [Subtitle editor](../design/screens/subtitle-editor.webp) |
| MUL-010 | Show the review progress of each language | Should | [6](phases/06-subtitles.md) | [Project](../design/screens/project.webp), [Languages](../design/screens/languages.webp) |

## Live transcription

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| VIV-001 | Capture audio from the microphone | Must | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp) |
| VIV-002 | Choose the input device | Must | [8](phases/08-advanced.md) | [Record audio](../design/screens/record.webp), [Live transcription: setup](../design/screens/live-setup.webp) |
| VIV-003 | Capture the sound of the system, where supported | Should | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp) |
| VIV-004 | Transcribe meetings and interviews live | Must | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp), [Live transcription: session](../design/screens/live-session.webp) |
| VIV-005 | Show the text as people speak | Must | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp) |
| VIV-006 | Detect the language automatically | Should | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp), [Live transcription: session](../design/screens/live-session.webp) |
| VIV-007 | Translate in real time | Should | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp), [Live transcription: session](../design/screens/live-session.webp) |
| VIV-008 | Recognise speakers during the capture | Could | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp), [Live transcription: session](../design/screens/live-session.webp) |
| VIV-009 | Show subtitles in a window of their own | Should | [8](phases/08-advanced.md) | [Floating captions](../design/screens/live-captions.webp) |
| VIV-010 | Copy the text while recording | Should | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp) |
| VIV-011 | Save the recording automatically | Must | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp) |
| VIV-012 | Keep recording while the user works in other apps | Must | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp), [Floating captions](../design/screens/live-captions.webp) |
| VIV-013 | Export the transcript at the end | Must | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp), [Live transcription: end](../design/screens/live-summary.webp) |
| VIV-014 | Set the processing interval | Should | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp) |
| VIV-015 | Show a permanent indicator while recording | Must | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp), [Floating captions](../design/screens/live-captions.webp) |
| VIV-016 | Transcribe again with a more accurate model when the recording ends | Should | [8](phases/08-advanced.md) | [Live transcription: setup](../design/screens/live-setup.webp), [Live transcription: end](../design/screens/live-summary.webp) |
| VIV-017 | Keep the audio already recorded if the app closes unexpectedly | Must | [8](phases/08-advanced.md) | [Live transcription: session](../design/screens/live-session.webp) |

## Projects and history

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| PRJ-001 | Create unlimited projects | Must | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp), [Empty project](../design/screens/empty-project.webp) |
| PRJ-002 | Organise them in folders | Must | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp) |
| PRJ-003 | Add several audio and video files to a project | Must | [2](phases/02-foundation.md) | [Project](../design/screens/project.webp), [Import media](../design/screens/import-media.webp) |
| PRJ-004 | Group transcripts | Must | [3](phases/03-transcription.md) | [Project](../design/screens/project.webp) |
| PRJ-005 | Link translations to the original file | Must | [4](phases/04-translation.md) | [Project](../design/screens/project.webp) |
| PRJ-006 | Keep settings for each project | Should | [2](phases/02-foundation.md) | [Project](../design/screens/project.webp), [Project settings](../design/screens/project-settings.webp) |
| PRJ-007 | Keep a history of transcripts | Must | [3](phases/03-transcription.md) | [History](../design/screens/history.webp) |
| PRJ-008 | Keep a history of translations | Must | [4](phases/04-translation.md) | [History](../design/screens/history.webp) |
| PRJ-009 | Search across every project | Should | [5](phases/05-editor.md) | [Library](../design/screens/library.webp), [Global search](../design/screens/global-search.webp) |
| PRJ-010 | Use custom tags | Should | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp) |
| PRJ-011 | Mark favourites | Should | [2](phases/02-foundation.md) | [Start](../design/screens/home.webp), [Projects](../design/screens/projects.webp) |
| PRJ-012 | Add notes | Should | [5](phases/05-editor.md) | [Project](../design/screens/project.webp) |
| PRJ-013 | Record the dates of creation and change | Must | [2](phases/02-foundation.md) | [Start](../design/screens/home.webp), [Projects](../design/screens/projects.webp) |
| PRJ-014 | Duplicate projects | Should | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp) |
| PRJ-015 | Back up and restore | Must | [5](phases/05-editor.md) | [Backup and sharing](../design/screens/backup.webp) |
| PRJ-016 | Import and export projects | Should | [5](phases/05-editor.md) | [Backup and sharing](../design/screens/backup.webp) |
| PRJ-017 | Recover unfinished work | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp) |
| PRJ-018 | Archive projects | Should | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp) |
| PRJ-019 | Send deleted projects to a bin before removing them for good | Should | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp) |

## Export and integration

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| EXP-001 | Export TXT as plain text | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| EXP-002 | Export DOCX as an editable document | Should | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-003 | Export PDF as a final document | Should | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-004 | Export SRT as subtitles | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| EXP-005 | Export VTT as web subtitles | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| EXP-006 | Export ASS as styled subtitles | Must | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| EXP-007 | Export CSV as structured data | Should | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-008 | Export JSON for integration and automation | Should | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-009 | Export XLSX as a spreadsheet | Could | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-010 | Export MP3 and WAV as processed audio | Should | [7](phases/07-video.md) | [Export](../design/screens/export.webp) |
| EXP-011 | Export MP4 and MKV as rendered video | Must | [7](phases/07-video.md) | [Export](../design/screens/export.webp) |
| EXP-012 | Export whole transcripts | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| EXP-013 | Export only the translation | Must | [4](phases/04-translation.md) | [Languages](../design/screens/languages.webp), [Export](../design/screens/export.webp) |
| EXP-014 | Export original and translation together | Must | [4](phases/04-translation.md) | [Export](../design/screens/export.webp) |
| EXP-015 | Export with speaker names | Should | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-016 | Export with timestamps | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| EXP-017 | Export a time range | Should | [5](phases/05-editor.md) | [Export](../design/screens/export.webp) |
| EXP-018 | Copy straight to the clipboard | Must | [3](phases/03-transcription.md) | [Export](../design/screens/export.webp) |
| EXP-019 | Share projects as a file | Should | [5](phases/05-editor.md) | [Backup and sharing](../design/screens/backup.webp) |
| EXP-020 | Work with other tools through the command line (CLI) | Should | [10](phases/10-ecosystem.md) | [Automation](../design/screens/automation.webp) |
| EXP-021 | Offer a local API for future automation | Could | [10](phases/10-ecosystem.md) | [Automation](../design/screens/automation.webp) |
| EXP-022 | Set a file name pattern for batch exports | Should | [6](phases/06-subtitles.md) | [Export](../design/screens/export.webp) |
| EXP-023 | Keep the local API off by default, limited to this computer and with authentication | Must | [10](phases/10-ecosystem.md) | [Automation](../design/screens/automation.webp) |

## Interface and experience

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| UIX-001 | Have a visual identity of its own and a premium finish | Must | [1](phases/01-design-system.md) | [Component gallery](../design/screens/component-gallery.webp) |
| UIX-002 | Offer a start screen | Must | [2](phases/02-foundation.md) | [Start](../design/screens/home.webp) |
| UIX-003 | Show recent projects | Must | [2](phases/02-foundation.md) | [Start](../design/screens/home.webp) |
| UIX-004 | Offer a new transcription screen | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp) |
| UIX-005 | Offer a media import screen | Must | [2](phases/02-foundation.md) | [Import media](../design/screens/import-media.webp) |
| UIX-006 | Offer a transcript editor | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp) |
| UIX-007 | Offer a translation editor | Must | [5](phases/05-editor.md) | [Translation editor](../design/screens/translation-editor.webp) |
| UIX-008 | Offer a subtitle editor | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp) |
| UIX-009 | Offer a model manager | Must | [3](phases/03-transcription.md) | [Models](../design/screens/models.webp) |
| UIX-010 | Offer a task manager | Must | [3](phases/03-transcription.md) | [Tasks](../design/screens/tasks.webp) |
| UIX-011 | Offer a history screen | Should | [3](phases/03-transcription.md) | [History](../design/screens/history.webp) |
| UIX-012 | Offer a settings screen | Must | [1](phases/01-design-system.md) | [Settings: general and appearance](../design/screens/settings-general.webp) |
| UIX-013 | Offer dark and light themes | Must | [1](phases/01-design-system.md) | [Component gallery](../design/screens/component-gallery.webp), [Settings: general and appearance](../design/screens/settings-general.webp) |
| UIX-014 | Adapt the interface to the size of the window | Must | [1](phases/01-design-system.md) | [Settings: general and appearance](../design/screens/settings-general.webp), [Editor in a small window](../design/screens/small-window.webp) |
| UIX-015 | Customise keyboard shortcuts | Should | [5](phases/05-editor.md) | [Settings: shortcuts](../design/screens/settings-shortcuts.webp) |
| UIX-016 | Resize panels | Must | [1](phases/01-design-system.md) | [Component gallery](../design/screens/component-gallery.webp), [Settings: general and appearance](../design/screens/settings-general.webp), [Editor in a small window](../design/screens/small-window.webp) |
| UIX-017 | Drag and drop | Must | [2](phases/02-foundation.md) | [Projects](../design/screens/projects.webp), [Empty project](../design/screens/empty-project.webp), [Import media](../design/screens/import-media.webp) |
| UIX-018 | Show progress indicators | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp), [Transcription in progress](../design/screens/transcription-progress.webp), [Tasks](../design/screens/tasks.webp) |
| UIX-019 | Show notifications | Should | [3](phases/03-transcription.md) | [Settings: general and appearance](../design/screens/settings-general.webp), [Notifications](../design/screens/notifications.webp) |
| UIX-020 | Offer a context menu | Should | [5](phases/05-editor.md) | [Projects](../design/screens/projects.webp), [Global search](../design/screens/global-search.webp) |
| UIX-021 | Offer a global search | Should | [5](phases/05-editor.md) | [Global search](../design/screens/global-search.webp) |
| UIX-022 | Be accessible | Must | [1](phases/01-design-system.md) | [Component gallery](../design/screens/component-gallery.webp), [Settings: general and appearance](../design/screens/settings-general.webp) |
| UIX-023 | Support different screen scales | Must | [1](phases/01-design-system.md) | [Settings: general and appearance](../design/screens/settings-general.webp), [Editor in a small window](../design/screens/small-window.webp) |
| UIX-024 | Use discreet and fluid animations | Should | [1](phases/01-design-system.md) | [Component gallery](../design/screens/component-gallery.webp), [Settings: general and appearance](../design/screens/settings-general.webp) |
| UIX-025 | Ship the interface in Brazilian Portuguese, with texts ready for other languages | Must | [1](phases/01-design-system.md) | [Settings: general and appearance](../design/screens/settings-general.webp) |
| UIX-026 | Guide the first run: detect the hardware, suggest a model and transcribe a sample | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp) |
| UIX-027 | Allow a whole transcript to be reviewed with the keyboard alone | Must | [5](phases/05-editor.md) | [Transcript editor](../design/screens/transcript-editor.webp), [Settings: shortcuts](../design/screens/settings-shortcuts.webp) |

## Security and privacy

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| SEG-001 | Process locally by default | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-002 | Never send audio to external servers automatically | Must | [2](phases/02-foundation.md) | [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| SEG-003 | Open external connections only when asked or configured | Must | [2](phases/02-foundation.md) | [Providers](../design/screens/providers.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| SEG-004 | Protect API keys in the secure storage of the operating system | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp) |
| SEG-005 | Offer optional encryption of projects | Could | [10](phases/10-ecosystem.md) | [Project settings](../design/screens/project-settings.webp), [Backup and sharing](../design/screens/backup.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-006 | Control the permissions to access files | Must | [2](phases/02-foundation.md) | [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-007 | Delete temporary files safely | Must | [3](phases/03-transcription.md) | [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-008 | Let the user clear the history | Should | [3](phases/03-transcription.md) | [History](../design/screens/history.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-009 | Control which data is sent to the APIs | Must | [3](phases/03-transcription.md) | [Providers](../design/screens/providers.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| SEG-010 | Keep logs free of keys and private content | Must | [2](phases/02-foundation.md) | [Settings: privacy and storage](../design/screens/settings-privacy.webp), [Settings: diagnostics](../design/screens/settings-diagnostics.webp) |
| SEG-011 | Keep the original files | Must | [2](phases/02-foundation.md) | [Project](../design/screens/project.webp), [Audio tools](../design/screens/audio-tools.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-012 | Work offline after the models are installed | Must | [3](phases/03-transcription.md) | [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-013 | Collect no telemetry without explicit consent | Must | [2](phases/02-foundation.md) | [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-014 | Offer a strict offline mode that blocks every network connection | Must | [3](phases/03-transcription.md) | [Settings: privacy and storage](../design/screens/settings-privacy.webp) |
| SEG-015 | Show on screen when a task uses an external service, and which one | Must | [3](phases/03-transcription.md) | [Start](../design/screens/home.webp), [New transcription](../design/screens/new-transcription.webp), [Providers](../design/screens/providers.webp), [Settings: privacy and storage](../design/screens/settings-privacy.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |

## Hardware

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| HAR-001 | Detect the processor | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-002 | Detect the memory | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-003 | Detect the GPU | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-004 | Detect the video memory, when available | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-005 | Detect hardware accelerators | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-006 | Choose a compatible backend automatically | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-007 | Configure the acceleration by hand | Should | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-008 | Optimise for Apple silicon | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-009 | Support CUDA on NVIDIA GPUs | Should | [3](phases/03-transcription.md) | [Model details](../design/screens/model-details.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-010 | Support Vulkan, when available | Should | [3](phases/03-transcription.md) | [Model details](../design/screens/model-details.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-011 | Support the CPU as the universal fallback | Must | [3](phases/03-transcription.md) | [Model details](../design/screens/model-details.webp), [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-012 | Suggest the right model size automatically | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [New transcription](../design/screens/new-transcription.webp), [Models](../design/screens/models.webp) |
| HAR-013 | Warn about memory use | Must | [3](phases/03-transcription.md) | [New transcription](../design/screens/new-transcription.webp), [Transcription in progress](../design/screens/transcription-progress.webp), [Models](../design/screens/models.webp), [Settings: performance](../design/screens/settings-performance.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| HAR-014 | Estimate the space the models need | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Models](../design/screens/models.webp) |
| HAR-015 | Offer a performance benchmark | Should | [3](phases/03-transcription.md) | [Performance](../design/screens/benchmark.webp) |
| HAR-016 | Implement acceleration per backend, because CUDA, Metal, Vulkan and CPU have needs of their own | Must | [3](phases/03-transcription.md) | [Settings: performance](../design/screens/settings-performance.webp) |
| HAR-017 | Fall back to the CPU when the GPU fails, and tell the user | Must | [3](phases/03-transcription.md) | [Settings: performance](../design/screens/settings-performance.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |

## Quality

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| QUA-001 | Have unit tests in Rust | Must | [2](phases/02-foundation.md) | n/a |
| QUA-002 | Have integration tests between modules | Must | [2](phases/02-foundation.md) | n/a |
| QUA-003 | Test the communication between Tauri and the interface | Must | [2](phases/02-foundation.md) | n/a |
| QUA-004 | Test with small and large audio files | Must | [3](phases/03-transcription.md) | n/a |
| QUA-005 | Test with different languages | Must | [3](phases/03-transcription.md) | n/a |
| QUA-006 | Test with different accents | Must | [3](phases/03-transcription.md) | n/a |
| QUA-007 | Test with simultaneous speakers | Must | [8](phases/08-advanced.md) | n/a |
| QUA-008 | Test the sync of the subtitles | Must | [6](phases/06-subtitles.md) | [Subtitle editor](../design/screens/subtitle-editor.webp), [Quality check](../design/screens/subtitle-quality.webp) |
| QUA-009 | Test the exports | Must | [3](phases/03-transcription.md) | n/a |
| QUA-010 | Test the recovery of tasks | Must | [3](phases/03-transcription.md) | n/a |
| QUA-011 | Test the use of memory | Must | [3](phases/03-transcription.md) | n/a |
| QUA-012 | Test long-running stability | Must | [7](phases/07-video.md) | n/a |
| QUA-013 | Test on Windows, macOS and Linux | Must | [1](phases/01-design-system.md) | n/a |
| QUA-014 | Test installation and updates | Must | [10](phases/10-ecosystem.md) | n/a |
| QUA-015 | Test security and the storage of credentials | Must | [3](phases/03-transcription.md) | n/a |
| QUA-016 | Keep a fixed set of reference audio and measure the word error rate at each version | Must | [3](phases/03-transcription.md) | [Performance](../design/screens/benchmark.webp) |
| QUA-017 | Measure translation quality on a fixed set, with care for names, numbers and negations | Must | [4](phases/04-translation.md) | [Performance](../design/screens/benchmark.webp) |

## What sets it apart

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| DIF-001 | Run two or more transcriptions and highlight where they disagree and may be wrong | Should | [8](phases/08-advanced.md) | [Compare transcripts](../design/screens/compare-transcripts.webp) |
| DIF-002 | Translate with cross review: one model translates, another reviews and a third rates the fidelity | Should | [9](phases/09-contextual-intelligence.md) | [Compare translations](../design/screens/compare-translations.webp) |
| DIF-003 | Search a word in the whole library and open the file at the exact moment | Must | [5](phases/05-editor.md) | [Library](../design/screens/library.webp), [Global search](../design/screens/global-search.webp) |
| DIF-004 | Dub with synthetic voices, keeping the timing | Could | [8](phases/08-advanced.md) | [Dubbing](../design/screens/dubbing.webp) |
| DIF-005 | Choose among different voices for the dubbing | Could | [8](phases/08-advanced.md) | [Dubbing](../design/screens/dubbing.webp) |
| DIF-006 | Create dynamic subtitles with word highlights, animations and professional styles | Should | [6](phases/06-subtitles.md) | [Subtitle style](../design/screens/subtitle-style.webp) |
| DIF-007 | Gather transcripts, interviews, documentaries and recordings in a searchable knowledge library | Should | [9](phases/09-contextual-intelligence.md) | [Library](../design/screens/library.webp) |
| DIF-008 | Search by meaning, beyond the exact word | Should | [9](phases/09-contextual-intelligence.md) | [Library](../design/screens/library.webp) |
| DIF-009 | Require confirmed consent before cloning a person's voice, if cloning is included | Could | [8](phases/08-advanced.md) | [Dubbing](../design/screens/dubbing.webp), [Warnings and confirmations](../design/screens/dialogs.webp) |
| DIF-010 | Mark synthetic audio in the metadata | Could | [8](phases/08-advanced.md) | [Dubbing](../design/screens/dubbing.webp) |

## Plugins

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| PLG-001 | Accept transcription plugins | Should | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-002 | Accept translation plugins | Should | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-003 | Accept diarization plugins | Could | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-004 | Accept audio processing plugins | Could | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-005 | Accept export plugins | Should | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-006 | Accept AI plugins | Could | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-007 | Accept provider plugins | Should | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-008 | Accept plugins with custom models | Could | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-009 | Offer an SDK to build extensions | Should | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp), [Automation](../design/screens/automation.webp) |
| PLG-010 | Control the versions and the compatibility of plugins | Must | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-011 | Give each plugin its own permissions | Must | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-012 | Turn plugins on and off independently | Must | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |
| PLG-013 | Isolate plugins, so one that fails does not bring the app down | Must | [10](phases/10-ecosystem.md) | [Plugins](../design/screens/plugins.webp) |

## Distribution

| ID | Requirement | Priority | Phase | Screens |
|---|---|---|---|---|
| DIS-001 | Offer an .exe installer for Windows | Must | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-002 | Offer an .msi installer for Windows | Should | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-003 | Offer a .dmg for macOS | Must | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-004 | Offer an .app for macOS | Must | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-005 | Offer a .deb for Linux | Must | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-006 | Offer an .rpm for Linux | Should | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-007 | Offer an AppImage for Linux | Must | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-008 | Update automatically | Must | [10](phases/10-ecosystem.md) | [Settings: updates](../design/screens/settings-updates.webp) |
| DIS-009 | Sign the installers, where possible | Must | [10](phases/10-ecosystem.md) | [Settings: updates](../design/screens/settings-updates.webp), [Install](../design/screens/install.webp) |
| DIS-010 | Install without external dependencies | Must | [10](phases/10-ecosystem.md) | [Install](../design/screens/install.webp) |
| DIS-011 | Download models on demand | Must | [3](phases/03-transcription.md) | [First run](../design/screens/first-run.webp), [Models](../design/screens/models.webp), [Install](../design/screens/install.webp) |
| DIS-012 | Offer a full installation with models already chosen | Could | [10](phases/10-ecosystem.md) | [First run](../design/screens/first-run.webp), [Install](../design/screens/install.webp) |
| DIS-013 | Uninstall with control over the models and projects kept | Should | [10](phases/10-ecosystem.md) | [Uninstall](../design/screens/uninstall.webp) |
| DIS-014 | Notarise the app on macOS, so it opens without being blocked | Must | [10](phases/10-ecosystem.md) | [Settings: updates](../design/screens/settings-updates.webp), [Install](../design/screens/install.webp) |
| DIS-015 | Include the licence notices of every component and model that ships | Must | [10](phases/10-ecosystem.md) | [About and licences](../design/screens/settings-about.webp) |
<!-- plan:end -->
