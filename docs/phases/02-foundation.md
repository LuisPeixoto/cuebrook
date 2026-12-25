# Phase 2: Foundation (v0.2.0)

**Goal.** A person creates a project, brings in any audio or video, closes the app and finds everything in place. There is no AI yet: this phase is judged by never losing or touching a file.

**Depends on.** Phase 1.

## What ships

- **Core crates**: domain, storage, media and logs, none of them aware of the interface.
- **SQLite database** with a versioned schema, migrations and a backup before each one.
- **Data model ready for what comes**: many tracks per media, layers of text, times in whole milliseconds.
- **Projects**: folders, tags, favourites, duplicate, archive and a bin that keeps items for thirty days.
- **Import** of seventeen formats, folders and drag and drop, read as a stream; format, duration, tracks and sample rate detected by FFmpeg.
- **Files that go wrong**: damaged, protected, without audio, moved or deleted, each with a clear way out.
- **Diagnostics**: structured logs with no private content, a health page and a report the user reads before saving.

<!-- plan:start -->
## Screens

12 new, 1 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Settings: general and appearance](../../design/screens/settings-general.webp) | Grows | Start-up behaviour and where projects are kept | PLT-012 |
| [Start](../../design/screens/home.webp) | New | Recent projects, favourites and shortcuts to import | PRJ-011, PRJ-013, UIX-002, UIX-003 |
| [Projects](../../design/screens/projects.webp) | New | Folders, tags, favourites, duplicate, archive and bin | ENT-020, PRJ-001, PRJ-002, PRJ-010, PRJ-011, PRJ-013, PRJ-014, PRJ-018, PRJ-019, UIX-017 |
| [Project](../../design/screens/project.webp) | New | Media list, source file checks and project data | PLT-020, ENT-031, PRJ-003, PRJ-006, SEG-011 |
| [Empty project](../../design/screens/empty-project.webp) | New | First steps and drop target of a new project | ENT-020, PRJ-001, UIX-017 |
| [Project settings](../../design/screens/project-settings.webp) | New | Name, folder, tags and settings that belong to the project | PRJ-006 |
| [Import media](../../design/screens/import-media.webp) | New | Every format, folders, track choice, checks and clear errors | ENT-001, ENT-002, ENT-003, ENT-004, ENT-005, ENT-006, ENT-007, ENT-008, ENT-009, ENT-010, ENT-011, ENT-012, ENT-013, ENT-014, ENT-015, ENT-016, ENT-017, ENT-018, ENT-019, ENT-020, ENT-021, ENT-026, ENT-027, ENT-028, ENT-029, ENT-030, VID-021, PRJ-003, UIX-005, UIX-017 |
| [Audio tools](../../design/screens/audio-tools.webp) | New | The original is never touched | AUD-021, SEG-011 |
| [New transcription](../../design/screens/new-transcription.webp) | New | Nothing leaves the computer unless the user asks | SEG-002 |
| [Providers](../../design/screens/providers.webp) | New | No connection without a request | SEG-002, SEG-003 |
| [Settings: privacy and storage](../../design/screens/settings-privacy.webp) | New | Folder permissions, no telemetry and protected originals | AUD-021, SEG-002, SEG-003, SEG-006, SEG-010, SEG-011, SEG-013 |
| [Settings: diagnostics](../../design/screens/settings-diagnostics.webp) | New | Database, logs without private content and repair | PLT-009, PLT-014, PLT-015, PLT-019, SEG-010 |
| [Warnings and confirmations](../../design/screens/dialogs.webp) | New | Missing and damaged files | ENT-029, ENT-031, SEG-002, SEG-003 |

## Features

60 requirements.

### Platform and architecture

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PLT-007 | Keep a modular architecture, ready for new models, providers and features | Must | n/a |
| PLT-008 | Run heavy processing in Rust, without blocking the interface | Must | n/a |
| PLT-009 | Keep interface and core talking efficiently, with progress events and no raw media crossing over | Must | [Settings: diagnostics](../../design/screens/settings-diagnostics.webp) |
| PLT-012 | Keep projects, settings, models and history on the computer | Must | [Settings: general and appearance](../../design/screens/settings-general.webp) |
| PLT-014 | Keep detailed logs, with diagnosis and recovery from errors | Must | [Settings: diagnostics](../../design/screens/settings-diagnostics.webp) |
| PLT-015 | Use a local database (SQLite) for projects and metadata | Must | [Settings: diagnostics](../../design/screens/settings-diagnostics.webp) |
| PLT-019 | Version the database schema and migrate old projects without loss | Must | [Settings: diagnostics](../../design/screens/settings-diagnostics.webp) |
| PLT-020 | Allow several audio tracks in the data model from the start, so dubbing needs no rework | Must | [Project](../../design/screens/project.webp) |

### Media and audio sources

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| ENT-001 | Accept MP3 audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-002 | Accept WAV audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-003 | Accept FLAC audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-004 | Accept AAC audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-005 | Accept M4A audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-006 | Accept OGG audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-007 | Accept OPUS audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-008 | Accept WMA audio | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-009 | Accept AIFF audio | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-010 | Accept MP4 video | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-011 | Accept MKV video | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-012 | Accept MOV video | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-013 | Accept AVI video | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-014 | Accept WebM video | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-015 | Accept MPEG video | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-016 | Accept M4V video | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-017 | Accept TS video | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-018 | Extract the audio of videos automatically | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-019 | Import several files at once | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-020 | Drag and drop files onto the interface | Must | [Projects](../../design/screens/projects.webp), [Empty project](../../design/screens/empty-project.webp), [Import media](../../design/screens/import-media.webp) |
| ENT-021 | Import whole folders | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-026 | Import recordings made with microphones and recorders | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-027 | Stream large files instead of loading them whole into memory | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-028 | Detect format, duration, sample rate, channels and other properties of the audio | Must | [Import media](../../design/screens/import-media.webp) |
| ENT-029 | Say clearly when a file is damaged, protected or has no audio track | Must | [Import media](../../design/screens/import-media.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| ENT-030 | Let the user pick the audio track when a video has more than one | Should | [Import media](../../design/screens/import-media.webp) |
| ENT-031 | Notice when a source file was moved or deleted, and let the user find it again | Should | [Project](../../design/screens/project.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |

### Video and rendering

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| VID-021 | Use FFmpeg to extract, convert, edit tracks and render | Must | [Import media](../../design/screens/import-media.webp) |

### Audio tools

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| AUD-021 | Always keep the original file | Must | [Audio tools](../../design/screens/audio-tools.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |

### Projects and history

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PRJ-001 | Create unlimited projects | Must | [Projects](../../design/screens/projects.webp), [Empty project](../../design/screens/empty-project.webp) |
| PRJ-002 | Organise them in folders | Must | [Projects](../../design/screens/projects.webp) |
| PRJ-003 | Add several audio and video files to a project | Must | [Project](../../design/screens/project.webp), [Import media](../../design/screens/import-media.webp) |
| PRJ-006 | Keep settings for each project | Should | [Project](../../design/screens/project.webp), [Project settings](../../design/screens/project-settings.webp) |
| PRJ-010 | Use custom tags | Should | [Projects](../../design/screens/projects.webp) |
| PRJ-011 | Mark favourites | Should | [Start](../../design/screens/home.webp), [Projects](../../design/screens/projects.webp) |
| PRJ-013 | Record the dates of creation and change | Must | [Start](../../design/screens/home.webp), [Projects](../../design/screens/projects.webp) |
| PRJ-014 | Duplicate projects | Should | [Projects](../../design/screens/projects.webp) |
| PRJ-018 | Archive projects | Should | [Projects](../../design/screens/projects.webp) |
| PRJ-019 | Send deleted projects to a bin before removing them for good | Should | [Projects](../../design/screens/projects.webp) |

### Interface and experience

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| UIX-002 | Offer a start screen | Must | [Start](../../design/screens/home.webp) |
| UIX-003 | Show recent projects | Must | [Start](../../design/screens/home.webp) |
| UIX-005 | Offer a media import screen | Must | [Import media](../../design/screens/import-media.webp) |
| UIX-017 | Drag and drop | Must | [Projects](../../design/screens/projects.webp), [Empty project](../../design/screens/empty-project.webp), [Import media](../../design/screens/import-media.webp) |

### Security and privacy

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| SEG-002 | Never send audio to external servers automatically | Must | [New transcription](../../design/screens/new-transcription.webp), [Providers](../../design/screens/providers.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| SEG-003 | Open external connections only when asked or configured | Must | [Providers](../../design/screens/providers.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| SEG-006 | Control the permissions to access files | Must | [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-010 | Keep logs free of keys and private content | Must | [Settings: privacy and storage](../../design/screens/settings-privacy.webp), [Settings: diagnostics](../../design/screens/settings-diagnostics.webp) |
| SEG-011 | Keep the original files | Must | [Project](../../design/screens/project.webp), [Audio tools](../../design/screens/audio-tools.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |
| SEG-013 | Collect no telemetry without explicit consent | Must | [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-001 | Have unit tests in Rust | Must | n/a |
| QUA-002 | Have integration tests between modules | Must | n/a |
| QUA-003 | Test the communication between Tauri and the interface | Must | n/a |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-storage-and-media`: how FFmpeg is shipped (a separate LGPL program), and where files live
2. `feat/core-domain`
3. `feat/storage`
4. `feat/storage-migrations`
5. `feat/ffmpeg-sidecar`
6. `feat/media-probe`
7. `feat/waveform-peaks`
8. `feat/project-commands`
9. `feat/logs`
10. `feat/home-screen`
11. `feat/projects-screen`
12. `feat/project-screen`
13. `feat/import-screen`
14. `feat/missing-media`
15. `feat/diagnostics-screen`
16. `test/media-fixtures`: one small file of each format, plus damaged ones
17. `test/end-to-end-import`
18. `docs/guides-projects-import`
19. `release/0.2.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | Long paths, files in use, drives by letter; installer brings `ffmpeg.exe` |
| macOS | Access to folders asked by the system; `ffmpeg` signed with the app; both processors |
| Linux | `ffmpeg` in the package, never the one of the system; case-sensitive names |

## Done when

- A folder with one file of each format is imported, the app closes and opens again, and everything is there, on the three systems.
- A four-hour file is imported with less than 10% more memory than a ten-minute one.
- The checksum of every source file is the same before and after a full session.
- A database of version 0.1 or of a broken half-migration opens, or says why and offers the backup.
- Killing the app during an import leaves no half project.

## Risks

| Risk | Answer |
|---|---|
| FFmpeg brings licence obligations | A separate program built with LGPL options only, its notice shown in the app, and the choice recorded in an ADR |
| Paths with accents, spaces, long names or network drives | One function for paths, and fixtures with those names on the three systems |
