# Phase 5: Editor (v0.5.0)

**Goal.** Reviewing is faster than typing: a person corrects an hour of speech without touching the mouse, and never loses a change.

**Depends on.** Phase 4.

## What ships

- **The transcript editor**: click a word to hear it, the word being spoken in red, uncertain words marked, split, join, times by hand.
- **Undo that covers everything**, a full history, and saving every five seconds.
- **Waveform and timeline** with zoom, drawn from peaks computed in Rust.
- **Find, replace and filters** by speaker, language, state and confidence.
- **Side by side** with the translation.
- **Speakers by hand**: names, colours, merge and split.
- **One passage again** with another model, and words aligned again after an edit.
- **Search across every project**, the command palette, editable shortcuts, backup and sharing, and the document exports.

<!-- plan:start -->
## Screens

7 new, 8 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Editor in a small window](../../design/screens/small-window.webp) | Grows | The editor itself in tabs, driven by the keyboard | EDT-013 |
| [Projects](../../design/screens/projects.webp) | Grows | Context menu on every item | UIX-020 |
| [Project](../../design/screens/project.webp) | Grows | Notes | PRJ-012 |
| [Backup and sharing](../../design/screens/backup.webp) | New | Backup, restore, import, export and sharing as a file | PRJ-015, PRJ-016, EXP-019 |
| [Audio tools](../../design/screens/audio-tools.webp) | Grows | Waveform of the file | AUD-018 |
| [Transcript editor](../../design/screens/transcript-editor.webp) | Grows | The complete editor, synced with audio and waveform | TRS-025, EDT-001, EDT-002, EDT-003, EDT-004, EDT-005, EDT-006, EDT-007, EDT-008, EDT-009, EDT-010, EDT-011, EDT-012, EDT-013, EDT-014, EDT-016, EDT-020, EDT-021, EDT-022, EDT-023, EDT-024, EDT-025, EDT-026, EDT-027, EDT-028, EDT-031, EDT-032, VID-006, UIX-006, UIX-027 |
| [Find, replace and filter](../../design/screens/find-replace.webp) | New | Search, bulk replace and filters in the transcript | EDT-017, EDT-018, EDT-019 |
| [Edit history](../../design/screens/edit-history.webp) | New | Every change, compared and restorable | EDT-015 |
| [Speakers](../../design/screens/speakers.webp) | New | Names, colours, manual correction, merge and split | FAL-004, FAL-012, FAL-015, FAL-016, EDT-007, EDT-020 |
| [Translation editor](../../design/screens/translation-editor.webp) | Grows | Side-by-side editing in sync with the audio | EDT-029, EDT-030, UIX-007 |
| [Subtitle editor](../../design/screens/subtitle-editor.webp) | Grows | Waveform under the subtitles | VID-006 |
| [Export](../../design/screens/export.webp) | Grows | DOCX, PDF, spreadsheets, data, ranges and selections | EDT-022, EXP-002, EXP-003, EXP-007, EXP-008, EXP-009, EXP-015, EXP-017 |
| [Library](../../design/screens/library.webp) | New | Exact search in every project, opened at the right moment | EDT-017, PRJ-009, DIF-003 |
| [Settings: shortcuts](../../design/screens/settings-shortcuts.webp) | New | Every shortcut, editable, with conflicts shown | EDT-013, UIX-015, UIX-027 |
| [Global search](../../design/screens/global-search.webp) | New | Speech, projects, terms and commands in one place | PRJ-009, UIX-020, UIX-021, DIF-003 |

## Features

58 requirements.

### Transcription

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TRS-025 | Transcribe one passage again, without repeating the whole file | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |

### Speakers

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| FAL-004 | Give speakers custom names | Must | [Speakers](../../design/screens/speakers.webp) |
| FAL-012 | Correct speakers by hand | Must | [Speakers](../../design/screens/speakers.webp) |
| FAL-015 | Give each speaker a colour | Must | [Speakers](../../design/screens/speakers.webp) |
| FAL-016 | Merge two speakers, or split one into two | Must | [Speakers](../../design/screens/speakers.webp) |

### Transcript editor

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EDT-001 | Edit any word or sentence | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-002 | Correct recognition errors | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-003 | Insert and remove words | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-004 | Split sentences | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-005 | Join segments | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-006 | Adjust timestamps by hand | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-007 | Edit the names of speakers | Must | [Transcript editor](../../design/screens/transcript-editor.webp), [Speakers](../../design/screens/speakers.webp) |
| EDT-008 | Change the punctuation | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-009 | Mark uncertain words | Should | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-010 | Highlight passages with low confidence | Should | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-011 | Play the audio of each segment | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-012 | Play a specific word or sentence | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-013 | Move between segments with the keyboard | Must | [Editor in a small window](../../design/screens/small-window.webp), [Transcript editor](../../design/screens/transcript-editor.webp), [Settings: shortcuts](../../design/screens/settings-shortcuts.webp) |
| EDT-014 | Undo and redo changes | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-015 | Keep a full history of changes | Should | [Edit history](../../design/screens/edit-history.webp) |
| EDT-016 | Save automatically | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-017 | Search the text | Must | [Find, replace and filter](../../design/screens/find-replace.webp), [Library](../../design/screens/library.webp) |
| EDT-018 | Replace words in bulk | Must | [Find, replace and filter](../../design/screens/find-replace.webp) |
| EDT-019 | Find every occurrence of a term | Must | [Find, replace and filter](../../design/screens/find-replace.webp) |
| EDT-020 | Filter by speaker | Should | [Transcript editor](../../design/screens/transcript-editor.webp), [Speakers](../../design/screens/speakers.webp) |
| EDT-021 | Filter by language | Should | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-022 | Export only the selected passages | Should | [Transcript editor](../../design/screens/transcript-editor.webp), [Export](../../design/screens/export.webp) |
| EDT-023 | Click a word and hear its audio | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-024 | Play the selected passage automatically | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-025 | Follow the text while the audio plays | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-026 | Highlight the word being spoken | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-027 | Move the playback position on the timeline | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-028 | Zoom the waveform | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-029 | Keep the original text and the translation in sync | Must | [Translation editor](../../design/screens/translation-editor.webp) |
| EDT-030 | Edit the original and the translation side by side | Must | [Translation editor](../../design/screens/translation-editor.webp) |
| EDT-031 | Align the times of the words again after the text is edited | Should | [Transcript editor](../../design/screens/transcript-editor.webp) |
| EDT-032 | Mark each segment as pending, reviewed or approved | Should | [Transcript editor](../../design/screens/transcript-editor.webp) |

### Video and rendering

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| VID-006 | Show the waveform of the audio | Must | [Transcript editor](../../design/screens/transcript-editor.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |

### Audio tools

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| AUD-018 | Show the waveform | Must | [Audio tools](../../design/screens/audio-tools.webp) |

### Projects and history

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PRJ-009 | Search across every project | Should | [Library](../../design/screens/library.webp), [Global search](../../design/screens/global-search.webp) |
| PRJ-012 | Add notes | Should | [Project](../../design/screens/project.webp) |
| PRJ-015 | Back up and restore | Must | [Backup and sharing](../../design/screens/backup.webp) |
| PRJ-016 | Import and export projects | Should | [Backup and sharing](../../design/screens/backup.webp) |

### Export and integration

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EXP-002 | Export DOCX as an editable document | Should | [Export](../../design/screens/export.webp) |
| EXP-003 | Export PDF as a final document | Should | [Export](../../design/screens/export.webp) |
| EXP-007 | Export CSV as structured data | Should | [Export](../../design/screens/export.webp) |
| EXP-008 | Export JSON for integration and automation | Should | [Export](../../design/screens/export.webp) |
| EXP-009 | Export XLSX as a spreadsheet | Could | [Export](../../design/screens/export.webp) |
| EXP-015 | Export with speaker names | Should | [Export](../../design/screens/export.webp) |
| EXP-017 | Export a time range | Should | [Export](../../design/screens/export.webp) |
| EXP-019 | Share projects as a file | Should | [Backup and sharing](../../design/screens/backup.webp) |

### Interface and experience

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| UIX-006 | Offer a transcript editor | Must | [Transcript editor](../../design/screens/transcript-editor.webp) |
| UIX-007 | Offer a translation editor | Must | [Translation editor](../../design/screens/translation-editor.webp) |
| UIX-015 | Customise keyboard shortcuts | Should | [Settings: shortcuts](../../design/screens/settings-shortcuts.webp) |
| UIX-020 | Offer a context menu | Should | [Projects](../../design/screens/projects.webp), [Global search](../../design/screens/global-search.webp) |
| UIX-021 | Offer a global search | Should | [Global search](../../design/screens/global-search.webp) |
| UIX-027 | Allow a whole transcript to be reviewed with the keyboard alone | Must | [Transcript editor](../../design/screens/transcript-editor.webp), [Settings: shortcuts](../../design/screens/settings-shortcuts.webp) |

### What sets it apart

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| DIF-003 | Search a word in the whole library and open the file at the exact moment | Must | [Library](../../design/screens/library.webp), [Global search](../../design/screens/global-search.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-editor`: how the text is edited, and how long transcripts are drawn
2. `feat/edit-log`: every change as an operation that can be undone
3. `feat/audio-player`
4. `feat/transcript-editor`
5. `feat/word-follow`
6. `feat/waveform-zoom`
7. `feat/word-alignment`
8. `feat/reprocess-passage`
9. `feat/find-replace`
10. `feat/edit-history`
11. `feat/manual-speakers`
12. `feat/side-by-side`
13. `feat/project-search`
14. `feat/command-palette`
15. `feat/shortcuts`
16. `feat/backup-restore`
17. `feat/project-files`
18. `feat/exports-documents`: DOCX, PDF, CSV, JSON and XLSX
19. `feat/notes-and-menus`
20. `test/editor-operations`: random edits, undone to the start
21. `test/long-transcript`: four hours at 60 frames per second
22. `docs/guides-editor`
23. `release/0.5.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | WASAPI output; Ctrl shortcuts; AltGr never captured |
| macOS | CoreAudio output; ⌘ shortcuts; no conflict with the ones of the system |
| Linux | PipeWire, PulseAudio and ALSA output |

## Done when

- An hour of the reference audio is reviewed with the keyboard alone, recorded as an end-to-end test.
- Thousands of random edits, undone one by one, return the exact original.
- The app is killed while typing and loses at most five seconds.
- A transcript of four hours scrolls at 60 frames per second on the three systems.
- Clicking a word starts the audio within 100 ms and within one word of the right place.

## Risks

| Risk | Answer |
|---|---|
| Playback of audio differs between webviews | Audio is decoded and played in Rust, and the interface only shows the position |
| Input methods for accents, Chinese and Japanese | Editing is tested with composed input on the three systems |
