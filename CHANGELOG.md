# Changelog

All notable changes are listed here, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.0] - 2026-12-28

Speech becomes text, and text becomes any language, on your own computer, with no account and no key.

### Added

- Plugins of eight kinds, in a box with no files and no network, with permissions, signatures and versions, a page to discover them, a kit and three complete examples.
- `cuebrook` in a terminal: transcribe, translate, tell who speaks, export, convert subtitles and bring models.
- A folder where every new file is transcribed, and a local API with a password, both off by default.
- Projects that only open with a password, that close by themselves, and shared files with a password. The format is the one of age.
- The page of updates, ready for signed versions of the app and of its components. This version was made before there was a key to sign with, so it does not update itself, and says so.
- A full installation for computers without internet, with the models already in a folder.
- Uninstalling from inside the app, with the choice of what stays.
- The full text of every licence that ships, in the app.
- Text review by a model of this computer: grammar, punctuation, misheard words and names, accepted one by one. What changes the meaning is never suggested.
- Analysis: summary, titles, chapters, topics, quotes, questions and answers, minutes and notes, each one with its moment.
- People and context: names, offices and terms underlined, and what each passage does.
- A ready glossary of 951 countries, capitals, offices, organisations and terms, with categories, dates and sources. Offices ask to be checked again after 90 days.
- Cross review of translations by a second and a third engine, words translated in more than one way, and idioms explained.
- Search by meaning in the whole library, from one language to another, with saved searches and topics.
- Paragraphs, and a verbatim text, in the exported files. Names that a project always expects.
- Speakers found by themselves, also when they speak at once, with interruptions, roles and a list of passages in doubt. A project can know the same voices in other files.
- Sound treatment in a copy: noise, reverberation, silence, volume, equaliser, speed, pitch, cuts, and voice apart from music. Texts and subtitles keep the times of the original.
- Recording, and live transcription of the microphone and of the sound of the computer, with translation and captions over any other app. A crash loses at most a second.
- Transcripts of different models side by side, with the places where they disagree.
- Files with several languages, with the language of each passage.
- Dubbing with ready voices in 31 languages, in the time of the original, mixed with it, and always marked as synthetic.
- Finished videos: subtitles drawn in the picture, bilingual, or in tracks that are turned on and off, one file for each language in a single task.
- The encoder of the video card is used when there is one: VideoToolbox, Media Foundation, NVENC or VAAPI. AV1 is written on every computer.
- When only tracks change, the picture is copied with no loss. Audio tracks can be kept, replaced and added.
- A finished piece of six seconds to watch first, that also says the size and the time of the whole.
- MP3 and WAV of the original audio, and AV1 videos are read.
- Subtitles made from any text, cut by meaning, by pauses and by reading speed, that follow the text when it changes.
- A subtitle editor with the video, a check of quality with a fix for each problem, and styles with outline, shadow, background, word highlight and entrances.
- The preview of a subtitle is drawn by the same code as the final video, in Arabic, Chinese, Hindi or any other writing.
- Video inside the app, in step with the sound, and a light preview for the formats that the system does not play.
- The editor: click a word to hear it, follow the word that is said, split, join, times by hand, states, notes, and a waveform with zoom. A whole transcript is
  reviewed with the keyboard alone, and every shortcut can be changed.
- Speakers with names, roles and colours, merged and split by hand.
- Find and replace in a file or in a project, with each change seen before it is made.
- A history of every change, that compares any two moments and brings back a version or a single passage.
- A passage heard again with another model, and words aligned again with the sound.
- A search over everything that was ever said, that opens the file at the moment, and a palette of commands.
- DOCX, PDF and XLSX, and many languages and formats exported at once, with names of speakers, a range or a selection.
- Backups to a folder of yours, by hand or every day, and projects shared as one file.
- Notes in projects, and the menu of the right button on every item.
- Translation into many languages in one task, with the times of the original. It runs on this computer, or with OpenAI, DeepL, Google and compatible services.
- Outdated and locked passages: a change in the original marks its translations, and what a person approved is never replaced.
- Several versions of a translation, compared passage by passage.
- Glossaries with terms to translate, to keep or to spell in one way, and import from CSV.
- Subtitles of other programs are opened, translated and converted, in eight formats and any encoding.
- Every change of a text can be undone, and is saved by itself.
- The computer does not sleep during a task, and a notice comes before the spending limit.

- Transcription with eight Whisper models, or with a GGML model of your own. The text appears as it is heard, with a time and a confidence for each word.
- A first run that suggests a model for the computer, downloads it and transcribes a sample.
- A queue with priorities, pause and retries. After a crash or a power cut, a task goes on from the last saved passage.
- Detection of speech before the model listens, and a mark on what it was unsure of or repeated.
- Expected names, that help the model to write them.
- Export to TXT, SRT and VTT, and copy to the clipboard.
- Video cards: Metal on Apple silicon, Vulkan on Windows and Linux. A card is used only after it transcribed a sample right and faster than the processor.
- Outside services, for who wants them: OpenAI, Deepgram, AssemblyAI, Google and compatible ones. Keys stay in the keychain of the system, a question comes before
  anything is sent, and each service has a limit for the month.
- Pages of models, performance, tasks, history and notices, and a strict offline mode.

### Fixed

- An import could stop for ever while a file was being prepared, once in some hundreds of files. This happens in 0.2.0: update.

### Known limits

- The installers have no certificate, so the system asks before the first opening.
- This version does not update itself: the next one has to be downloaded and installed over it. The library stays.
- The `.AppImage` shows the light preview in the place of the video. The `.deb` and `.rpm` packages play it.
- Nobody from outside has reviewed the security of plugins, of the local API, of the updates and of the projects with a password.
- The review and the analysis were measured with short texts made for the tests. The offices of the ready glossary come from Wikidata and were not checked one by one.
- Recording was tried with a file in the place of the microphone, and not yet with real devices on every system.
- With four people or more, speakers can be joined. Saying how many there are helps.
- Video cards were tried on two computers: a virtual Mac, where the card was right and slower, and a Mac with a Radeon, whose card wrote the wrong text and was refused.
- The outside services were tested against a server that imitates them, and not with real keys.
- The languages were measured with synthetic voices. The only recording of a person with a checked text is in English.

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

[Unreleased]: https://github.com/LuisPeixoto/cuebrook/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/LuisPeixoto/cuebrook/compare/v0.2.0...v1.0.0
[0.2.0]: https://github.com/LuisPeixoto/cuebrook/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/LuisPeixoto/cuebrook/releases/tag/v0.1.0
