# Phase 3: Transcription (v0.3.0)

**Goal.** Two hours of speech become text on the user's own computer, with no account and no key, and a power cut in the middle loses at most thirty seconds.

**Depends on.** Phase 2.

## What ships

- **One contract for every engine**: what it can do, how it reports progress, how it stops. The interface shows only what the chosen engine offers.
- **Engines in a process of their own**, so a model that runs out of memory takes down a task and not the app.
- **whisper.cpp** as the default, with Metal, CUDA, Vulkan and CPU; Faster-Whisper as an optional component; Distil-Whisper models.
- **Model manager**: catalogue, resumable downloads checked by size and SHA-256, versions, licences, imports and free space.
- **Providers**: OpenAI, Deepgram, Google, AssemblyAI and compatible services, with keys in the keychain of the system.
- **Tasks**: queue, priorities, pause, retries, recovery after a crash, limits of memory and of tasks at once.
- **Times and confidence by word**, speech detection before inference, and a warning on loops and invented text.
- **Hardware**: detection, suggestion of a model, benchmark and fallback to the CPU.
- **First run** that ends with a transcribed sample, and the first exports: TXT, SRT, VTT and clipboard.

<!-- plan:start -->
## Screens

12 new, 11 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Settings: general and appearance](../../design/screens/settings-general.webp) | Grows | Which notifications to show | UIX-019 |
| [Start](../../design/screens/home.webp) | Grows | Tasks in progress and unfinished work to resume | PLT-016, TAR-010, TAR-011, TAR-020, PRJ-017, UIX-018, SEG-001, SEG-015 |
| [Project](../../design/screens/project.webp) | Grows | Transcripts grouped by media | ENT-023, PRJ-004 |
| [First run](../../design/screens/first-run.webp) | New | Hardware detection, suggested model, downloads and a sample | TRS-012, MOD-002, MOD-003, MOD-011, MOD-018, MOD-030, UIX-026, HAR-001, HAR-002, HAR-003, HAR-004, HAR-005, HAR-006, HAR-008, HAR-012, HAR-014, DIS-011 |
| [Import media](../../design/screens/import-media.webp) | Grows | Long files go on to transcription | TRS-019 |
| [Audio tools](../../design/screens/audio-tools.webp) | Grows | Speech detection | AUD-009 |
| [New transcription](../../design/screens/new-transcription.webp) | Grows | Files, engine, model, language, parameters and estimates | ENT-022, TRS-001, TRS-002, TRS-003, TRS-004, TRS-005, TRS-006, TRS-007, TRS-008, TRS-009, TRS-010, TRS-011, TRS-012, TRS-013, TRS-014, TRS-015, TRS-016, TRS-017, TRS-018, TRS-019, TRS-020, TRS-021, TRS-022, TRS-023, TRS-029, MOD-011, MOD-030, MOD-032, UIX-004, SEG-015, HAR-007, HAR-012, HAR-013 |
| [Transcription in progress](../../design/screens/transcription-progress.webp) | New | Live progress, text as it arrives, warnings, pause and cancel | TRS-026, TRS-027, TRS-030, TAR-005, TAR-006, TAR-010, TAR-011, TAR-021, UIX-018, HAR-013 |
| [Transcript editor](../../design/screens/transcript-editor.webp) | New | Read-only transcript with times and confidence by word | TRS-018, TRS-028, GEO-017 |
| [Export](../../design/screens/export.webp) | New | TXT, SRT, VTT and the clipboard | LEG-035, LEG-036, LEG-039, EXP-001, EXP-004, EXP-005, EXP-012, EXP-016, EXP-018 |
| [Models](../../design/screens/models.webp) | New | Catalogue, downloads, integrity, versions, licences and imports | TRS-001, TRS-002, TRS-003, TRS-004, TRS-005, TRS-012, MOD-001, MOD-002, MOD-003, MOD-004, MOD-005, MOD-006, MOD-007, MOD-008, MOD-009, MOD-010, MOD-011, MOD-014, MOD-015, MOD-016, MOD-017, MOD-018, MOD-019, MOD-031, UIX-009, HAR-012, HAR-013, HAR-014, DIS-011 |
| [Model details](../../design/screens/model-details.webp) | New | Languages, hardware, licence, versions and integrity | MOD-004, MOD-006, MOD-007, MOD-008, MOD-009, MOD-010, MOD-014, MOD-031, HAR-009, HAR-010, HAR-011 |
| [Performance](../../design/screens/benchmark.webp) | New | Speed and errors on this computer | MOD-012, HAR-015, QUA-016 |
| [Providers](../../design/screens/providers.webp) | Grows | Keys in the system keychain, connection test and what may be sent | TRS-006, TRS-007, TRS-008, TRS-009, TRS-010, MOD-020, MOD-021, MOD-022, MOD-023, MOD-024, MOD-025, MOD-030, SEG-004, SEG-009, SEG-015 |
| [Tasks](../../design/screens/tasks.webp) | New | Queue, priorities, retries, recovery and resource meters | PLT-010, PLT-011, TAR-001, TAR-002, TAR-003, TAR-004, TAR-005, TAR-006, TAR-007, TAR-010, TAR-011, TAR-012, TAR-013, TAR-014, TAR-015, TAR-016, TAR-017, TAR-018, TAR-021, UIX-010, UIX-018 |
| [History](../../design/screens/history.webp) | New | Runs and transcripts, with clearing | TAR-009, PRJ-007, UIX-011, SEG-008 |
| [Settings: performance](../../design/screens/settings-performance.webp) | New | Detected hardware, acceleration, limits and fallback | TAR-008, TAR-012, TAR-013, TAR-014, TAR-015, TAR-016, TAR-017, TAR-018, TAR-019, HAR-001, HAR-002, HAR-003, HAR-004, HAR-005, HAR-006, HAR-007, HAR-008, HAR-009, HAR-010, HAR-011, HAR-013, HAR-016, HAR-017 |
| [Settings: privacy and storage](../../design/screens/settings-privacy.webp) | Grows | Offline mode, connections made, temporary files and history | PLT-016, SEG-001, SEG-007, SEG-008, SEG-009, SEG-012, SEG-014, SEG-015 |
| [Settings: updates](../../design/screens/settings-updates.webp) | New | Updates of models | MOD-005 |
| [About and licences](../../design/screens/settings-about.webp) | Grows | Licences of the models | PLT-017, MOD-031 |
| [Warnings and confirmations](../../design/screens/dialogs.webp) | Grows | Memory, disk, GPU and what leaves the computer | MOD-019, MOD-032, TAR-016, TAR-019, SEG-009, SEG-015, HAR-013, HAR-017 |
| [Notifications](../../design/screens/notifications.webp) | New | Finished and failed tasks, with the next step | TAR-007, TAR-010, UIX-019 |
| [Install](../../design/screens/install.webp) | Grows | Models on demand | DIS-011 |

## Features

137 requirements.

### Platform and architecture

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PLT-010 | Process in parallel, with smart task management | Must | [Tasks](../../design/screens/tasks.webp) |
| PLT-011 | Allow several processing workers within the resources available | Should | [Tasks](../../design/screens/tasks.webp) |
| PLT-016 | Work fully offline in everything that uses local models | Must | [Start](../../design/screens/home.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| PLT-017 | Define one internal contract for transcription, met by Whisper, Faster-Whisper and external APIs | Must | [About and licences](../../design/screens/settings-about.webp) |

### Media and audio sources

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| ENT-022 | Transcribe audio alone, with no video needed | Must | [New transcription](../../design/screens/new-transcription.webp) |
| ENT-023 | Transcribe videos and keep the original file | Must | [Project](../../design/screens/project.webp) |

### Transcription

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TRS-001 | Transcribe with Whisper models | Must | [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| TRS-002 | Transcribe with Faster-Whisper | Should | [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| TRS-003 | Transcribe with whisper.cpp | Must | [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| TRS-004 | Transcribe with Distil-Whisper | Should | [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| TRS-005 | Allow other compatible models to be added later | Must | [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| TRS-006 | Support the OpenAI API | Must | [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp) |
| TRS-007 | Support Deepgram | Should | [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp) |
| TRS-008 | Support Google Speech-to-Text | Should | [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp) |
| TRS-009 | Support AssemblyAI | Should | [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp) |
| TRS-010 | Accept other compatible services by API | Should | [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp) |
| TRS-011 | Choose the transcription model by hand | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-012 | Choose the size of the model | Must | [First run](../../design/screens/first-run.webp), [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| TRS-013 | Detect the spoken language automatically | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-014 | Set the language by hand | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-015 | Transcribe in dozens of languages | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-016 | Recognise speech with different accents | Should | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-017 | Keep punctuation and sentence structure | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-018 | Give a timestamp to each segment | Must | [New transcription](../../design/screens/new-transcription.webp), [Transcript editor](../../design/screens/transcript-editor.webp) |
| TRS-019 | Transcribe long files | Must | [Import media](../../design/screens/import-media.webp), [New transcription](../../design/screens/new-transcription.webp) |
| TRS-020 | Offer levels of accuracy and speed | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-021 | Process on CPU or GPU, where supported | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-022 | Use hardware acceleration | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-023 | Adjust the inference parameters | Should | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-026 | Show progress in real time | Must | [Transcription in progress](../../design/screens/transcription-progress.webp) |
| TRS-027 | Cancel, pause and resume tasks, where technically possible | Must | [Transcription in progress](../../design/screens/transcription-progress.webp) |
| TRS-028 | Give a timestamp and a confidence to each word, the base of the synced editor and of dynamic subtitles | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| TRS-029 | Reduce invented text in silence and music, by detecting speech before inference | Must | [New transcription](../../design/screens/new-transcription.webp) |
| TRS-030 | Flag repeated loops and suspicious passages in the output of the model | Should | [Transcription in progress](../../design/screens/transcription-progress.webp) |

### Subtitles

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| LEG-035 | Export SRT | Must | [Export](../../design/screens/export.webp) |
| LEG-036 | Export VTT | Must | [Export](../../design/screens/export.webp) |
| LEG-039 | Export TXT | Must | [Export](../../design/screens/export.webp) |

### Models and providers

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| MOD-001 | Show a catalogue of the models available | Must | [Models](../../design/screens/models.webp) |
| MOD-002 | Offer free and open-source models | Must | [First run](../../design/screens/first-run.webp), [Models](../../design/screens/models.webp) |
| MOD-003 | Download models inside the app | Must | [First run](../../design/screens/first-run.webp), [Models](../../design/screens/models.webp) |
| MOD-004 | Install and remove models | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-005 | Update models | Should | [Models](../../design/screens/models.webp), [Settings: updates](../../design/screens/settings-updates.webp) |
| MOD-006 | Check the integrity of the files | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-007 | Show the size of the models | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-008 | Show the languages they support | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-009 | Show the hardware they need | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-010 | Show whether they work on CPU and GPU | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-011 | Choose the default model | Must | [First run](../../design/screens/first-run.webp), [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| MOD-012 | Test the performance | Should | [Performance](../../design/screens/benchmark.webp) |
| MOD-014 | Manage versions | Should | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp) |
| MOD-015 | Resume interrupted downloads | Must | [Models](../../design/screens/models.webp) |
| MOD-016 | Choose the folder where models are kept | Should | [Models](../../design/screens/models.webp) |
| MOD-017 | Import models by hand | Should | [Models](../../design/screens/models.webp) |
| MOD-018 | Detect models already installed | Should | [First run](../../design/screens/first-run.webp), [Models](../../design/screens/models.webp) |
| MOD-019 | Check the free disk space | Must | [Models](../../design/screens/models.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| MOD-020 | Add API keys | Must | [Providers](../../design/screens/providers.webp) |
| MOD-021 | Store the keys safely | Must | [Providers](../../design/screens/providers.webp) |
| MOD-022 | Configure each provider on its own | Must | [Providers](../../design/screens/providers.webp) |
| MOD-023 | Choose among the models of each API | Must | [Providers](../../design/screens/providers.webp) |
| MOD-024 | Test the connection | Must | [Providers](../../design/screens/providers.webp) |
| MOD-025 | Show limits and costs, when the provider reports them | Should | [Providers](../../design/screens/providers.webp) |
| MOD-030 | Never require an API key for the free local features | Must | [First run](../../design/screens/first-run.webp), [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp) |
| MOD-031 | Show the licence of each model, and warn when it forbids commercial use | Must | [Models](../../design/screens/models.webp), [Model details](../../design/screens/model-details.webp), [About and licences](../../design/screens/settings-about.webp) |
| MOD-032 | Show the estimated cost before sending a file to a paid API, when the price is known | Must | [New transcription](../../design/screens/new-transcription.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |

### Tasks

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TAR-001 | Keep a processing queue | Must | [Tasks](../../design/screens/tasks.webp) |
| TAR-002 | Accept several files in the queue | Must | [Tasks](../../design/screens/tasks.webp) |
| TAR-003 | Process in batches | Must | [Tasks](../../design/screens/tasks.webp) |
| TAR-004 | Give tasks a priority | Should | [Tasks](../../design/screens/tasks.webp) |
| TAR-005 | Pause and resume tasks | Must | [Transcription in progress](../../design/screens/transcription-progress.webp), [Tasks](../../design/screens/tasks.webp) |
| TAR-006 | Cancel tasks one by one | Must | [Transcription in progress](../../design/screens/transcription-progress.webp), [Tasks](../../design/screens/tasks.webp) |
| TAR-007 | Run failed tasks again | Must | [Tasks](../../design/screens/tasks.webp), [Notifications](../../design/screens/notifications.webp) |
| TAR-008 | Set automatic retries | Should | [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-009 | Keep a history of runs | Should | [History](../../design/screens/history.webp) |
| TAR-010 | Show the progress of each task and of the whole queue | Must | [Start](../../design/screens/home.webp), [Transcription in progress](../../design/screens/transcription-progress.webp), [Tasks](../../design/screens/tasks.webp), [Notifications](../../design/screens/notifications.webp) |
| TAR-011 | Estimate the time left | Should | [Start](../../design/screens/home.webp), [Transcription in progress](../../design/screens/transcription-progress.webp), [Tasks](../../design/screens/tasks.webp) |
| TAR-012 | Watch the CPU | Should | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-013 | Watch the memory | Should | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-014 | Watch the GPU | Should | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-015 | Watch the video memory | Should | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-016 | Watch the disk space | Must | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| TAR-017 | Limit the use of resources | Should | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-018 | Control how many tasks run at once | Must | [Tasks](../../design/screens/tasks.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| TAR-019 | Prevent crashes from lack of memory | Must | [Settings: performance](../../design/screens/settings-performance.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| TAR-020 | Recover tasks after an unexpected exit | Must | [Start](../../design/screens/home.webp) |
| TAR-021 | Save results as they arrive | Must | [Transcription in progress](../../design/screens/transcription-progress.webp), [Tasks](../../design/screens/tasks.webp) |

### Audio tools

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| AUD-009 | Detect speech | Must | [Audio tools](../../design/screens/audio-tools.webp) |

### Geopolitics, politics and journalism

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| GEO-017 | Never change the content to fit a political interpretation | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |

### Projects and history

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PRJ-004 | Group transcripts | Must | [Project](../../design/screens/project.webp) |
| PRJ-007 | Keep a history of transcripts | Must | [History](../../design/screens/history.webp) |
| PRJ-017 | Recover unfinished work | Must | [Start](../../design/screens/home.webp) |

### Export and integration

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EXP-001 | Export TXT as plain text | Must | [Export](../../design/screens/export.webp) |
| EXP-004 | Export SRT as subtitles | Must | [Export](../../design/screens/export.webp) |
| EXP-005 | Export VTT as web subtitles | Must | [Export](../../design/screens/export.webp) |
| EXP-012 | Export whole transcripts | Must | [Export](../../design/screens/export.webp) |
| EXP-016 | Export with timestamps | Must | [Export](../../design/screens/export.webp) |
| EXP-018 | Copy straight to the clipboard | Must | [Export](../../design/screens/export.webp) |

### Interface and experience

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| UIX-004 | Offer a new transcription screen | Must | [New transcription](../../design/screens/new-transcription.webp) |
| UIX-009 | Offer a model manager | Must | [Models](../../design/screens/models.webp) |
| UIX-010 | Offer a task manager | Must | [Tasks](../../design/screens/tasks.webp) |
| UIX-011 | Offer a history screen | Should | [History](../../design/screens/history.webp) |
| UIX-018 | Show progress indicators | Must | [Start](../../design/screens/home.webp), [Transcription in progress](../../design/screens/transcription-progress.webp), [Tasks](../../design/screens/tasks.webp) |
| UIX-019 | Show notifications | Should | [Settings: general and appearance](../../design/screens/settings-general.webp), [Notifications](../../design/screens/notifications.webp) |
| UIX-026 | Guide the first run: detect the hardware, suggest a model and transcribe a sample | Must | [First run](../../design/screens/first-run.webp) |

### Security and privacy

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| SEG-001 | Process locally by default | Must | [Start](../../design/screens/home.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-004 | Protect API keys in the secure storage of the operating system | Must | [Providers](../../design/screens/providers.webp) |
| SEG-007 | Delete temporary files safely | Must | [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-008 | Let the user clear the history | Should | [History](../../design/screens/history.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-009 | Control which data is sent to the APIs | Must | [Providers](../../design/screens/providers.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| SEG-012 | Work offline after the models are installed | Must | [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-014 | Offer a strict offline mode that blocks every network connection | Must | [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-015 | Show on screen when a task uses an external service, and which one | Must | [Start](../../design/screens/home.webp), [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |

### Hardware

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| HAR-001 | Detect the processor | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-002 | Detect the memory | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-003 | Detect the GPU | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-004 | Detect the video memory, when available | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-005 | Detect hardware accelerators | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-006 | Choose a compatible backend automatically | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-007 | Configure the acceleration by hand | Should | [New transcription](../../design/screens/new-transcription.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-008 | Optimise for Apple silicon | Must | [First run](../../design/screens/first-run.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-009 | Support CUDA on NVIDIA GPUs | Should | [Model details](../../design/screens/model-details.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-010 | Support Vulkan, when available | Should | [Model details](../../design/screens/model-details.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-011 | Support the CPU as the universal fallback | Must | [Model details](../../design/screens/model-details.webp), [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-012 | Suggest the right model size automatically | Must | [First run](../../design/screens/first-run.webp), [New transcription](../../design/screens/new-transcription.webp), [Models](../../design/screens/models.webp) |
| HAR-013 | Warn about memory use | Must | [New transcription](../../design/screens/new-transcription.webp), [Transcription in progress](../../design/screens/transcription-progress.webp), [Models](../../design/screens/models.webp), [Settings: performance](../../design/screens/settings-performance.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| HAR-014 | Estimate the space the models need | Must | [First run](../../design/screens/first-run.webp), [Models](../../design/screens/models.webp) |
| HAR-015 | Offer a performance benchmark | Should | [Performance](../../design/screens/benchmark.webp) |
| HAR-016 | Implement acceleration per backend, because CUDA, Metal, Vulkan and CPU have needs of their own | Must | [Settings: performance](../../design/screens/settings-performance.webp) |
| HAR-017 | Fall back to the CPU when the GPU fails, and tell the user | Must | [Settings: performance](../../design/screens/settings-performance.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-004 | Test with small and large audio files | Must | n/a |
| QUA-005 | Test with different languages | Must | n/a |
| QUA-006 | Test with different accents | Must | n/a |
| QUA-009 | Test the exports | Must | n/a |
| QUA-010 | Test the recovery of tasks | Must | n/a |
| QUA-011 | Test the use of memory | Must | n/a |
| QUA-015 | Test security and the storage of credentials | Must | n/a |
| QUA-016 | Keep a fixed set of reference audio and measure the word error rate at each version | Must | [Performance](../../design/screens/benchmark.webp) |

### Distribution

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| DIS-011 | Download models on demand | Must | [First run](../../design/screens/first-run.webp), [Models](../../design/screens/models.webp), [Install](../../design/screens/install.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-engine-process`
2. `feat/engine-contract`
3. `feat/worker-process`
4. `feat/whisper-cpp`
5. `feat/voice-detection`
6. `feat/word-times`
7. `feat/hardware-detection`
8. `feat/acceleration-backends`
9. `feat/model-catalogue`
10. `feat/model-downloads`
11. `feat/task-queue`
12. `feat/task-recovery`
13. `feat/keychain`
14. `feat/provider-contract`
15. `feat/providers`: one commit per service
16. `feat/faster-whisper`
17. `feat/exports-basic`
18. `feat/new-transcription-screen`
19. `feat/progress-and-tasks-screens`
20. `feat/models-and-providers-screens`
21. `feat/performance-and-privacy-screens`
22. `feat/first-run`
23. `test/reference-audio`: word error rate by version
24. `test/provider-failures`: time-outs, refusals, half answers
25. `docs/guides-transcription`
26. `release/0.3.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | CPU and Vulkan in the package, CUDA as a download; Credential Manager; 1 MB main stack |
| macOS | Metal on Apple silicon, CPU on Intel; Keychain; worker signed |
| Linux | CPU and Vulkan in the package, CUDA as a download; Secret Service, with a clear message when there is none |

## Done when

- Two hours of audio are transcribed offline; the app is killed in the middle and goes on from where it was, with at most 30 seconds lost.
- With strict offline mode on, a capture of the network shows no connection during the whole flow.
- A key never appears in logs, database, reports or exported projects; a test looks for it.
- A model larger than the free memory gives a warning and a smaller suggestion before it is loaded.
- The word error rate on the reference audio is recorded and does not get worse without a written reason.

## Risks

| Risk | Answer |
|---|---|
| Builds for four kinds of acceleration on three systems | One worker per backend, built in the pipeline; the CPU worker is always present |
| Faster-Whisper needs Python | Kept as an optional download in its own folder, never required |
| Prices and models of providers change | Read from the provider when it offers them; otherwise dated and marked as an estimate |
