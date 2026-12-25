# Phase 7: Video (v0.7.0)

**Goal.** The promise of the product is met: a two-hour video goes in, five finished videos come out, and no other program was opened.

**Depends on.** Phase 6.

## What ships

- **Burned subtitles** that look exactly like the preview, and **selectable subtitles** in several languages.
- **Tracks**: keep, replace or add audio; copy the video without encoding when only tracks change.
- **Codecs and quality**, with the encoder of the hardware when there is one.
- **Batches**: one video per language in a single task.
- **Light previews** for codecs the system cannot play.
- **Audio exports**: MP3 and WAV.

<!-- plan:start -->
## Screens

1 new, 7 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Import media](../../design/screens/import-media.webp) | Grows | Light previews for codecs the system cannot play | VID-023 |
| [New transcription](../../design/screens/new-transcription.webp) | Grows | Video straight to subtitles | VID-001 |
| [Subtitle editor](../../design/screens/subtitle-editor.webp) | Grows | Frame-by-frame control and the video export | VID-004, VID-007 |
| [Subtitle style](../../design/screens/subtitle-style.webp) | Grows | The same drawing in the preview and in the exported file | VID-019, VID-022 |
| [Video](../../design/screens/video-export.webp) | Grows | Burned or selectable subtitles, tracks, codecs, batches and hardware encoding | VID-001, VID-007, VID-008, VID-009, VID-010, VID-011, VID-012, VID-013, VID-014, VID-016, VID-017, VID-018, VID-019, VID-020, VID-022, VID-024 |
| [Dubbing](../../design/screens/dubbing.webp) | New | Extra audio tracks and the translated copy | VID-010, VID-011, VID-012 |
| [Export](../../design/screens/export.webp) | Grows | Audio and video files | VID-014, VID-015, EXP-010, EXP-011 |
| [Tasks](../../design/screens/tasks.webp) | Grows | Videos in batches | VID-020 |

## Features

22 requirements.

### Video and rendering

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| VID-001 | Import a video and create its subtitles automatically | Must | [New transcription](../../design/screens/new-transcription.webp), [Video](../../design/screens/video-export.webp) |
| VID-004 | Move frame by frame | Should | [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| VID-007 | Add subtitles to the video | Must | [Subtitle editor](../../design/screens/subtitle-editor.webp), [Video](../../design/screens/video-export.webp) |
| VID-008 | Burn subtitles into the picture (hardcoded) | Must | [Video](../../design/screens/video-export.webp) |
| VID-009 | Create videos with selectable subtitles (soft subtitles) | Must | [Video](../../design/screens/video-export.webp) |
| VID-010 | Replace the audio track | Should | [Video](../../design/screens/video-export.webp), [Dubbing](../../design/screens/dubbing.webp) |
| VID-011 | Create a translated copy of the video | Should | [Video](../../design/screens/video-export.webp), [Dubbing](../../design/screens/dubbing.webp) |
| VID-012 | Keep the original audio | Must | [Video](../../design/screens/video-export.webp), [Dubbing](../../design/screens/dubbing.webp) |
| VID-013 | Add subtitle tracks in several languages | Must | [Video](../../design/screens/video-export.webp) |
| VID-014 | Export only the video with subtitles | Must | [Video](../../design/screens/video-export.webp), [Export](../../design/screens/export.webp) |
| VID-015 | Export the extracted audio | Must | [Export](../../design/screens/export.webp) |
| VID-016 | Keep the original resolution and aspect ratio | Must | [Video](../../design/screens/video-export.webp) |
| VID-017 | Set frame rate, bitrate, codec and quality | Should | [Video](../../design/screens/video-export.webp) |
| VID-018 | Use hardware acceleration when rendering | Must | [Video](../../design/screens/video-export.webp) |
| VID-019 | Preview the result before exporting | Must | [Subtitle style](../../design/screens/subtitle-style.webp), [Video](../../design/screens/video-export.webp) |
| VID-020 | Process videos in batches | Should | [Video](../../design/screens/video-export.webp), [Tasks](../../design/screens/tasks.webp) |
| VID-022 | Make the subtitle look the same in the preview and in the exported video | Must | [Subtitle style](../../design/screens/subtitle-style.webp), [Video](../../design/screens/video-export.webp) |
| VID-023 | Create a light preview (proxy) when the system cannot play the original codec | Should | [Import media](../../design/screens/import-media.webp) |
| VID-024 | Copy the video without encoding it again when only the subtitle tracks change | Should | [Video](../../design/screens/video-export.webp) |

### Export and integration

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EXP-010 | Export MP3 and WAV as processed audio | Should | [Export](../../design/screens/export.webp) |
| EXP-011 | Export MP4 and MKV as rendered video | Must | [Export](../../design/screens/export.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-012 | Test long-running stability | Must | n/a |
<!-- plan:end -->

## Branches, in order

1. `feat/render-pipeline`
2. `feat/burned-subtitles`
3. `feat/selectable-subtitles`
4. `feat/track-editing`
5. `feat/hardware-encoding`
6. `feat/light-previews`
7. `feat/video-batches`
8. `feat/audio-exports`
9. `feat/video-screen`
10. `test/frame-comparison`: preview against exported frame
11. `test/two-hour-video`
12. `test/disk-full`
13. `docs/guides-video`
14. `release/0.7.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | Media Foundation, NVENC, Quick Sync and AMF |
| macOS | VideoToolbox |
| Linux | VAAPI and NVENC |

## Done when

- The goal of the product is met from end to end on the three systems, with a two-hour video and five languages.
- Preview and exported frame differ by at most one frame in time and by nothing visible in the drawing.
- When the disk fills up, the task stops, says so before starting when it can, and leaves no broken file.
- Resolution, aspect ratio and colour of the original are kept.

## Risks

| Risk | Answer |
|---|---|
| Encoders of the hardware behave differently | Detected by trying a short clip, with the software encoder as fallback |
| Codec patents and licences | Encoders of the system are used for H.264 and H.265; the ADR of FFmpeg says what ships |
