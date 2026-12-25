# Changelog

All notable changes are listed here, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-25

Projects and files. A person creates a project, brings in any audio or video, closes the app and finds everything in place. It does not transcribe yet.

### Added

- Projects in folders, with tags, favourites, copies, an archive and a bin that keeps for thirty days.
- Import of nine audio and eight video formats, chosen or dropped, by file or by folder. Each file is checked first: damaged, protected and silent ones are
  said, and the audio track is chosen when there is more than one.
- A light copy of the sound, the waveform and a small picture of each file. Four hours of audio are ready in seconds, with the memory of ten minutes.
- Files that moved are found again, and a different file in their place is refused.
- A local database with a backup before each update of its format, and a way back when it is damaged.
- Pages of privacy and diagnostics, a log that only accepts codes and numbers, and a report that is read before it is saved.
- An FFmpeg built by this project: LGPL, with no network, beside the app.

### Changed

- The title of the settings is above their menu, and the themes are in the order of the approved screens.

### Known limits

- The installers are not signed, so Windows and macOS ask before the first opening.
- AV1 videos come in, but have no small picture.
- Dropping files on the window and the dialogs that choose files have no automatic test, and nobody tried them on the three systems yet.
- The oldest versions of each system were not tried: Windows 10, macOS 13 and Linux distributions other than Ubuntu 22.04.

## [0.1.0] - 2026-12-25

The design system. The app opens and changes its appearance; it does not transcribe yet.

### Added

- The app on Windows, macOS and Linux, with installers for each one.
- Light, dark or the theme of the system, title bar included; four sizes; high contrast; reduced motion; Portuguese and English. Everything is remembered,
  and a damaged settings file is reported and left as it was.
- The kit: forty-one components with every state, live in *Settings, Components*, and usable with the keyboard alone.
- The approved design of 59 screens, and a roadmap that links each one to its phase and its requirements.

### Known limits

- The installers are not signed, so Windows and macOS ask before the first opening.
- The oldest versions of each system were not tried: Windows 10, macOS 13 and Linux distributions other than Ubuntu 22.04.
- Nobody who uses a screen reader every day has tried it yet.

[Unreleased]: https://github.com/LuisPeixoto/cuebrook/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/LuisPeixoto/cuebrook/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/LuisPeixoto/cuebrook/releases/tag/v0.1.0
