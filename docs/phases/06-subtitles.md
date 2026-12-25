# Phase 6: Subtitles (v0.6.0)

**Goal.** The text becomes subtitles a professional would accept, in any language, with the style seen on screen.

**Depends on.** Phase 5.

## What ships

- **Subtitles from the transcript**: split by meaning, by pauses and by reading speed.
- **The subtitle editor** with video, timeline and reading rules.
- **Style**: font, colour, outline, shadow, background, position, presets and word-by-word animation.
- **Quality check** with a fix for each problem; what changes the text is never automatic.
- **Bilingual subtitles**, and languages that split on their own.
- **Right-to-left writing**, and languages without spaces.
- **Formats**: SRT, VTT, ASS, SSA, SBV, TXT, CSV and JSON, imported and exported, in batches with name patterns.

<!-- plan:start -->
## Screens

3 new, 9 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Settings: general and appearance](../../design/screens/settings-general.webp) | Grows | The default subtitle style | LEG-034 |
| [Project](../../design/screens/project.webp) | Grows | Review progress by language | MUL-010 |
| [Open subtitles](../../design/screens/import-subtitles.webp) | Grows | SRT, VTT and ASS files opened for review | LEG-043 |
| [New transcription](../../design/screens/new-transcription.webp) | Grows | Subtitles as a next step | LEG-001 |
| [Transcript editor](../../design/screens/transcript-editor.webp) | Grows | Video beside the text | VID-002, VID-003 |
| [Speakers](../../design/screens/speakers.webp) | Grows | Speaker colours in subtitles | LEG-032 |
| [Languages](../../design/screens/languages.webp) | Grows | Subtitles, comparison and export by language, including right-to-left | LEG-046, MUL-004, MUL-005, MUL-006, MUL-007, MUL-009, MUL-010 |
| [Subtitle editor](../../design/screens/subtitle-editor.webp) | Grows | The complete editor with reading rules and video | LEG-001, LEG-002, LEG-004, LEG-007, LEG-008, LEG-009, LEG-010, LEG-011, LEG-012, LEG-013, LEG-014, LEG-015, LEG-016, LEG-045, VID-002, VID-003, VID-005, MUL-007, MUL-009, UIX-008, QUA-008 |
| [Subtitle style](../../design/screens/subtitle-style.webp) | New | Every visual option, presets, word highlight and animations | LEG-005, LEG-006, LEG-017, LEG-018, LEG-019, LEG-020, LEG-021, LEG-022, LEG-023, LEG-024, LEG-025, LEG-026, LEG-027, LEG-028, LEG-029, LEG-030, LEG-031, LEG-032, LEG-033, LEG-034, DIF-006 |
| [Quality check](../../design/screens/subtitle-quality.webp) | New | Reading speed, lines, duration, gaps and overlaps, with a fix for each | LEG-010, LEG-011, LEG-044, LEG-045, QUA-008 |
| [Video](../../design/screens/video-export.webp) | New | Preview with the timeline and bilingual subtitles | LEG-003, VID-002, VID-005 |
| [Export](../../design/screens/export.webp) | Grows | Styled subtitles, name patterns and batches by language | LEG-037, LEG-038, LEG-040, LEG-041, LEG-042, MUL-004, MUL-005, EXP-006, EXP-022 |

## Features

57 requirements.

### Subtitles

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| LEG-001 | Create subtitles from the transcript | Must | [New transcription](../../design/screens/new-transcription.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-002 | Create translated subtitles | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-003 | Create bilingual subtitles | Should | [Video](../../design/screens/video-export.webp) |
| LEG-004 | Create subtitles by speaker | Should | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-005 | Create word-by-word subtitles | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-006 | Create subtitles that highlight the current word | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-007 | Split very long sentences automatically | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-008 | Adjust the time on screen | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-009 | Recognise pauses | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-010 | Avoid subtitles too fast to read | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp), [Quality check](../../design/screens/subtitle-quality.webp) |
| LEG-011 | Avoid overlapping subtitles | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp), [Quality check](../../design/screens/subtitle-quality.webp) |
| LEG-012 | Fit the number of characters per line automatically | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-013 | Control the number of lines | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-014 | Set the minimum and maximum duration | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-015 | Set the gap between subtitles | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-016 | Sync with the audio automatically | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| LEG-017 | Choose the font | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-018 | Choose the size | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-019 | Choose the colour | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-020 | Apply bold | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-021 | Apply italics | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-022 | Set the outline | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-023 | Set the shadow | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-024 | Set the background | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-025 | Set the opacity | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-026 | Set the position | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-027 | Set the alignment | Must | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-028 | Set the spacing | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-029 | Set the margins | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-030 | Apply animations | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-031 | Highlight word by word | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-032 | Use a different colour for each speaker | Should | [Speakers](../../design/screens/speakers.webp), [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-033 | Offer ready-made visual styles | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-034 | Save custom styles | Must | [Settings: general and appearance](../../design/screens/settings-general.webp), [Subtitle style](../../design/screens/subtitle-style.webp) |
| LEG-037 | Export ASS | Must | [Export](../../design/screens/export.webp) |
| LEG-038 | Export SSA | Should | [Export](../../design/screens/export.webp) |
| LEG-040 | Export CSV | Should | [Export](../../design/screens/export.webp) |
| LEG-041 | Export JSON | Should | [Export](../../design/screens/export.webp) |
| LEG-042 | Export SBV | Could | [Export](../../design/screens/export.webp) |
| LEG-043 | Import existing SRT, VTT and ASS subtitles, to review or translate | Must | [Open subtitles](../../design/screens/import-subtitles.webp) |
| LEG-044 | Check quality before exporting: reading speed, lines, duration, gaps and overlaps | Should | [Quality check](../../design/screens/subtitle-quality.webp) |
| LEG-045 | Break lines by meaning, never parting an article from its noun or a first name from its surname | Should | [Subtitle editor](../../design/screens/subtitle-editor.webp), [Quality check](../../design/screens/subtitle-quality.webp) |
| LEG-046 | Support right-to-left writing and languages without spaces between words | Should | [Languages](../../design/screens/languages.webp) |

### Video and rendering

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| VID-002 | Watch the video inside the app | Must | [Transcript editor](../../design/screens/transcript-editor.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp), [Video](../../design/screens/video-export.webp) |
| VID-003 | Play, pause and move forward | Must | [Transcript editor](../../design/screens/transcript-editor.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| VID-005 | Show the timeline | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp), [Video](../../design/screens/video-export.webp) |

### Multilingual projects

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| MUL-004 | Export each language on its own | Must | [Languages](../../design/screens/languages.webp), [Export](../../design/screens/export.webp) |
| MUL-005 | Export every translation in one batch | Must | [Languages](../../design/screens/languages.webp), [Export](../../design/screens/export.webp) |
| MUL-006 | Compare versions across languages | Should | [Languages](../../design/screens/languages.webp) |
| MUL-007 | Sync the subtitles automatically | Must | [Languages](../../design/screens/languages.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| MUL-009 | Let one language split or join subtitles without changing the others | Should | [Languages](../../design/screens/languages.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| MUL-010 | Show the review progress of each language | Should | [Project](../../design/screens/project.webp), [Languages](../../design/screens/languages.webp) |

### Export and integration

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EXP-006 | Export ASS as styled subtitles | Must | [Export](../../design/screens/export.webp) |
| EXP-022 | Set a file name pattern for batch exports | Should | [Export](../../design/screens/export.webp) |

### Interface and experience

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| UIX-008 | Offer a subtitle editor | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-008 | Test the sync of the subtitles | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp), [Quality check](../../design/screens/subtitle-quality.webp) |

### What sets it apart

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| DIF-006 | Create dynamic subtitles with word highlights, animations and professional styles | Should | [Subtitle style](../../design/screens/subtitle-style.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-subtitle-drawing`: one renderer for the preview and for the final video
2. `feat/subtitle-model`
3. `feat/segmentation`
4. `feat/line-breaking`
5. `feat/reading-rules`
6. `feat/subtitle-formats`
7. `feat/video-player`
8. `feat/subtitle-editor`
9. `feat/subtitle-styles`
10. `feat/word-highlight`
11. `feat/bilingual`
12. `feat/right-to-left`
13. `feat/quality-check`
14. `feat/open-subtitles`
15. `feat/batch-export`
16. `test/format-round-trip`
17. `test/subtitle-fixtures`: real files with odd encodings
18. `docs/guides-subtitles`
19. `release/0.6.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | H.265 needs an extension of the store: fall back to the light preview |
| macOS | Codecs of AVFoundation |
| Linux | GStreamer plugins listed as dependencies of the packages, with the light preview as fallback |

## Done when

- Five languages are exported with no pending quality warning and every subtitle inside its limits.
- A file in each format is read, written and read again with the same content.
- Arabic, Chinese and Portuguese are drawn correctly in the preview on the three systems.
- No line ends with an article or parts a first name from its surname, in the reference text of each language.

## Risks

| Risk | Answer |
|---|---|
| Playing video in WebKitGTK depends on the codecs of the system | A light preview is created when the original cannot play; the check is made at import |
| Hostile or broken subtitle files | Parsers with limits and fuzz tests; styles never run anything |
