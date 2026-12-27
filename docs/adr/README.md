# Decisions

Each record says what was decided, why, and what it costs. A decision is changed by a new record, never by editing an old one.

| Number | Decision | Phase |
|---|---|---|
| [0001](0001-interface-stack.md) | React and TypeScript, with plain CSS and values only from tokens | 1 |
| [0002](0002-kit-as-a-package.md) | The kit is a package of its own, and the only way to draw | 1 |
| [0003](0003-the-app-measures-itself.md) | The app measures itself inside the real webview | 1 |
| [0004](0004-ffmpeg.md) | FFmpeg is built by this project, as a separate LGPL program with no network | 2 |
| [0005](0005-storage.md) | One SQLite database, working files beside it, originals only read | 2 |
| [0006](0006-engine-process.md) | Each engine is a program of its own, and proves itself before it is used | 3 |
| [0007](0007-local-translation.md) | Local translation with a model made for it, in numbered lines | 4 |
| [0008](0008-editor.md) | Changes are recorded as what left and what entered, and the core plays the sound | 5 |
| [0009](0009-subtitles.md) | Subtitles are a layer that follows its text, and one drawing serves the preview and the video | 6 |
| [0010](0010-video.md) | Video is written by the encoders of each system, with AV1 as the free one | 7 |
| [0011](0011-voices.md) | Voices are heard by a program of their own, over sherpa-onnx | 8 |
| [0012](0012-dubbing.md) | Dubbing speaks with ready voices, and imitates nobody | 8 |
| [0013](0013-understanding.md) | A model of this computer reads a text, and rules decide what it may change | 9 |
| [0014](0014-plugins.md) | A plugin is WebAssembly in a box, and only reads and writes lines | 10 |
| [0015](0015-local-api.md) | The local API is a small server of our own, off by default | 10 |
| [0016](0016-encryption.md) | A project with a password leaves the library when it closes | 10 |
| [0017](0017-updates.md) | Updates come from one signed list, by our own code | 10 |
| [0018](0018-films-on-linux.md) | On Linux, the films reach the window by an address of this computer | 10 |

## Still open

| Question | Decided in |
|---|---|
