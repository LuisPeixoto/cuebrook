# Roadmap

Cuebrook grows in ten phases. The first two had releases of their own. The others go out together, in **1.0.0**, after everything is
checked on **Windows, macOS and Linux**. Each page says which screens it
delivers, which requirements it meets, the branches in order, what needs care on each system and what "done" means.

The first phase is the [design system](design-system.md): every later phase is built from it and from the
[approved screens](screens.md).

<!-- plan:start -->
| Phase | Release | New screens | Screens that grow | Requirements | Progress |
|---|---|---|---|---|---|
| ✅ [1. Design system](phases/01-design-system.md) | v0.1.0 | 5 | 0 | 15 | [#1](https://github.com/LuisPeixoto/cuebrook/issues/1) |
| ✅ [2. Foundation](phases/02-foundation.md) | v0.2.0 | 9 | 1 | 60 | [#2](https://github.com/LuisPeixoto/cuebrook/issues/2) |
| ✅ [3. Transcription](phases/03-transcription.md) | v1.0.0 | 15 | 8 | 137 | [#3](https://github.com/LuisPeixoto/cuebrook/issues/3) |
| ✅ [4. Translation](phases/04-translation.md) | v1.0.0 | 7 | 12 | 44 | [#4](https://github.com/LuisPeixoto/cuebrook/issues/4) |
| ✅ [5. Editor](phases/05-editor.md) | v1.0.0 | 7 | 8 | 58 | [#5](https://github.com/LuisPeixoto/cuebrook/issues/5) |
| ✅ [6. Subtitles](phases/06-subtitles.md) | v1.0.0 | 3 | 9 | 57 | [#6](https://github.com/LuisPeixoto/cuebrook/issues/6) |
| ✅ [7. Video](phases/07-video.md) | v1.0.0 | 1 | 7 | 22 | [#7](https://github.com/LuisPeixoto/cuebrook/issues/7) |
| ✅ [8. Speakers, audio, live and dubbing](phases/08-advanced.md) | v1.0.0 | 7 | 11 | 60 | [#8](https://github.com/LuisPeixoto/cuebrook/issues/8) |
| ✅ [9. Contextual intelligence](phases/09-contextual-intelligence.md) | v1.0.0 | 2 | 9 | 47 | [#9](https://github.com/LuisPeixoto/cuebrook/issues/9) |
| ✅ [10. Ecosystem](phases/10-ecosystem.md) | v1.0.0 | 3 | 7 | 34 | [#10](https://github.com/LuisPeixoto/cuebrook/issues/10) |
<!-- plan:end -->

## How a phase is worked

1. **Scope.** The page of the phase is reviewed and approved before the first line of code.
2. **Branches in order**, each one tested for what it changes. The full checks, on the three systems, are at the end of the last phase.
3. **The real thing.** The app is opened and used with real files, beside the picture of each screen.
4. **Guides, changelog and screenshots** ship in the same phase.
5. **Release**, only after the last phase: version, tag, installers, checksums and notes. What was not tried is said.

## Which screen arrives when

**New** is the first version of a screen. **Grows** adds the features of that phase to a screen that already works.

<!-- matrix:start -->
| Screen | [1](phases/01-design-system.md) | [2](phases/02-foundation.md) | [3](phases/03-transcription.md) | [4](phases/04-translation.md) | [5](phases/05-editor.md) | [6](phases/06-subtitles.md) | [7](phases/07-video.md) | [8](phases/08-advanced.md) | [9](phases/09-contextual-intelligence.md) | [10](phases/10-ecosystem.md) |
|---|---|---|---|---|---|---|---|---|---|---|
| [Component gallery](../design/screens/component-gallery.webp) | **New** |  |  |  |  |  |  |  |  |  |
| [Settings: general and appearance](../design/screens/settings-general.webp) | **New** | Grows | Grows |  |  | Grows |  |  |  |  |
| [Editor in a small window](../design/screens/small-window.webp) | **New** |  |  |  | Grows |  |  |  |  |  |
| [Start](../design/screens/home.webp) |  | **New** | Grows |  |  |  |  |  |  |  |
| [Projects](../design/screens/projects.webp) |  | **New** |  |  | Grows |  |  |  |  |  |
| [Project](../design/screens/project.webp) |  | **New** | Grows | Grows | Grows | Grows |  |  |  |  |
| [Empty project](../design/screens/empty-project.webp) |  | **New** |  |  |  |  |  |  |  |  |
| [Project settings](../design/screens/project-settings.webp) |  | **New** |  | Grows |  |  |  |  | Grows | Grows |
| [Backup and sharing](../design/screens/backup.webp) |  |  |  |  | **New** |  |  |  |  | Grows |
| [First run](../design/screens/first-run.webp) |  |  | **New** |  |  |  |  |  |  | Grows |
| [Import media](../design/screens/import-media.webp) |  | **New** | Grows |  |  |  | Grows |  |  |  |
| [Record audio](../design/screens/record.webp) |  |  |  |  |  |  |  | **New** |  |  |
| [Audio tools](../design/screens/audio-tools.webp) |  |  | **New** |  | Grows |  |  | Grows |  |  |
| [Open subtitles](../design/screens/import-subtitles.webp) |  |  |  | **New** |  | Grows |  |  |  |  |
| [New transcription](../design/screens/new-transcription.webp) |  |  | **New** | Grows |  | Grows | Grows | Grows |  |  |
| [Transcription in progress](../design/screens/transcription-progress.webp) |  |  | **New** |  |  |  |  |  |  |  |
| [Transcript editor](../design/screens/transcript-editor.webp) |  |  | **New** |  | Grows | Grows |  |  |  |  |
| [Find, replace and filter](../design/screens/find-replace.webp) |  |  |  |  | **New** |  |  |  |  |  |
| [Edit history](../design/screens/edit-history.webp) |  |  |  |  | **New** |  |  |  | Grows |  |
| [Speakers](../design/screens/speakers.webp) |  |  |  |  | **New** | Grows |  | Grows | Grows |  |
| [Compare transcripts](../design/screens/compare-transcripts.webp) |  |  |  |  |  |  |  | **New** |  |  |
| [New translation](../design/screens/new-translation.webp) |  |  |  | **New** |  |  |  |  |  |  |
| [Translation editor](../design/screens/translation-editor.webp) |  |  |  | **New** | Grows |  |  | Grows | Grows |  |
| [Languages](../design/screens/languages.webp) |  |  |  | **New** |  | Grows |  |  |  |  |
| [Compare translations](../design/screens/compare-translations.webp) |  |  |  | **New** |  |  |  | Grows | Grows |  |
| [Glossaries](../design/screens/glossaries.webp) |  |  |  | **New** |  |  |  |  | Grows |  |
| [Subtitle editor](../design/screens/subtitle-editor.webp) |  |  |  | **New** | Grows | Grows | Grows | Grows |  |  |
| [Subtitle style](../design/screens/subtitle-style.webp) |  |  |  |  |  | **New** | Grows |  |  |  |
| [Quality check](../design/screens/subtitle-quality.webp) |  |  |  |  |  | **New** |  |  |  |  |
| [Video](../design/screens/video-export.webp) |  |  |  |  |  | **New** | Grows |  |  |  |
| [Dubbing](../design/screens/dubbing.webp) |  |  |  |  |  |  | **New** | Grows |  |  |
| [Export](../design/screens/export.webp) |  |  | **New** | Grows | Grows | Grows | Grows | Grows |  |  |
| [Analysis](../design/screens/analysis.webp) |  |  |  |  |  |  |  |  | **New** |  |
| [AI review](../design/screens/ai-review.webp) |  |  |  |  |  |  |  |  | **New** |  |
| [People and context](../design/screens/context.webp) |  |  |  |  |  |  |  | **New** | Grows |  |
| [Library](../design/screens/library.webp) |  |  |  |  | **New** |  |  |  | Grows |  |
| [Live transcription: setup](../design/screens/live-setup.webp) |  |  |  |  |  |  |  | **New** |  |  |
| [Live transcription: session](../design/screens/live-session.webp) |  |  |  |  |  |  |  | **New** |  |  |
| [Floating captions](../design/screens/live-captions.webp) |  |  |  |  |  |  |  | **New** |  |  |
| [Live transcription: end](../design/screens/live-summary.webp) |  |  |  |  |  |  |  | **New** | Grows |  |
| [Models](../design/screens/models.webp) |  |  | **New** | Grows |  |  |  | Grows |  |  |
| [Model details](../design/screens/model-details.webp) |  |  | **New** |  |  |  |  |  |  |  |
| [Performance](../design/screens/benchmark.webp) |  |  | **New** | Grows |  |  |  | Grows |  |  |
| [Providers](../design/screens/providers.webp) |  |  | **New** | Grows |  |  |  |  |  |  |
| [Tasks](../design/screens/tasks.webp) |  |  | **New** | Grows |  |  | Grows |  |  |  |
| [History](../design/screens/history.webp) |  |  | **New** | Grows |  |  |  |  |  |  |
| [Plugins](../design/screens/plugins.webp) |  |  |  |  |  |  |  |  |  | **New** |
| [Automation](../design/screens/automation.webp) |  |  |  |  |  |  |  |  |  | **New** |
| [Settings: shortcuts](../design/screens/settings-shortcuts.webp) |  |  |  |  | **New** |  |  |  |  |  |
| [Settings: performance](../design/screens/settings-performance.webp) |  |  | **New** | Grows |  |  |  |  |  |  |
| [Settings: privacy and storage](../design/screens/settings-privacy.webp) |  | **New** | Grows |  |  |  |  |  |  | Grows |
| [Settings: updates](../design/screens/settings-updates.webp) |  |  | **New** |  |  |  |  |  |  | Grows |
| [Settings: diagnostics](../design/screens/settings-diagnostics.webp) |  | **New** |  |  |  |  |  |  |  |  |
| [About and licences](../design/screens/settings-about.webp) | **New** |  | Grows |  |  |  |  |  |  | Grows |
| [Warnings and confirmations](../design/screens/dialogs.webp) |  | **New** | Grows | Grows |  |  |  | Grows |  |  |
| [Global search](../design/screens/global-search.webp) |  |  |  |  | **New** |  |  |  |  |  |
| [Notifications](../design/screens/notifications.webp) |  |  | **New** | Grows |  |  |  |  |  |  |
| [Install](../design/screens/install.webp) | **New** |  | Grows |  |  |  |  |  |  | Grows |
| [Uninstall](../design/screens/uninstall.webp) |  |  |  |  |  |  |  |  |  | **New** |
<!-- matrix:end -->

## Ideas, not planned

Collaboration between people, a web or mobile version, and hosting of projects in a cloud. None of them is in the requirements.
