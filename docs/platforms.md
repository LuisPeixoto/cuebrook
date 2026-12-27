# Windows, macOS and Linux

Cuebrook must work the same on the three systems from the first release. This page says what that means and how it is checked.

## What is supported

| System | Minimum | Webview | Installers |
|---|---|---|---|
| Windows | 10 (22H2), x86-64 | WebView2 (Chromium) | `.exe`, `.msi` |
| macOS | 13, Apple silicon and Intel | WKWebView (Safari) | `.dmg` and `.app` for each processor |
| Linux | Ubuntu 22.04 or equivalent, x86-64 | WebKitGTK 4.1 | `.AppImage`, `.deb`, `.rpm` |

## Installing an unsigned version

The installers are not signed yet ([#13](https://github.com/LuisPeixoto/cuebrook/issues/13)), so the system asks before the first opening:

- **Windows:** in the blue window, choose *More info* and then *Run anyway*.
- **macOS:** try to open it once, then go to *System Settings*, *Privacy & Security*, and choose *Open Anyway*.
- **Linux:** the `.AppImage` needs permission to run: `chmod +x Cuebrook*.AppImage`.

Each release has a `SHA256SUMS` file to check what was downloaded.

## macOS with Intel

It is supported: this version was written on one. Everything works there but the video card, that gave wrong text with whisper.cpp on every one that was tried, so models run on the processor. An hour of
recording takes longer than on Apple silicon. The checks of each push run on Apple silicon, and the installer for Intel is built there and opened by hand.

## Where they differ, and the rule for each case

| Difference | Rule |
|---|---|
| Three webviews draw the interface | Only web features present in all three; native controls restyled by the kit; the app measures itself in each one |
| Codecs of video | Never assumed. The file is tried at import, and a light preview is made when the system cannot play it. An `.AppImage` always uses the light preview |
| Audio, in and out | Played and recorded in Rust: WASAPI, CoreAudio, and PipeWire, PulseAudio or ALSA. The window only shows the position |
| Sound of the system | WASAPI loopback, taps of CoreAudio from macOS 14.2, monitors of PipeWire or PulseAudio. Where it is missing, the screen says so |
| Captions above other windows | Asked of the system. On Wayland the desktop decides |
| Acceleration of models | Metal, CUDA and Vulkan are separate workers. The CPU one is always there |
| Encoders of video | VideoToolbox, Media Foundation, NVENC, Quick Sync, AMF, VAAPI: detected by trying, with software as fallback |
| Keys and passwords | Credential Manager, Keychain, Secret Service. When Linux has none, the app says so and does not keep the key |
| Paths, case and line endings | One function for paths; no names that differ only by case; LF in text files, through `.gitattributes` |
| Files in use on Windows | New file, then swap, with retries. The same code runs on the three |
| Shortcuts | One table: ⌘ on macOS, Ctrl on Windows and Linux |
| Window | Controls on the side each system expects; scaling from 100% to 200%; several monitors |
| Fonts | Archivo is in the package; other alphabets come from the system |
| Programs that ship beside the app | `cuebrook-ffmpeg` and `cuebrook-ffprobe`. On Linux they are in `/usr/bin`, so they never take the name of the ones of the system |
| Small main stack on Windows | Long work and large parsers run on threads with their own stack |

## How it is checked

- **Every push**: format, lints, types, tests and build on the three systems, and the built app opens on each one and
  [measures its own screens](adr/0003-the-app-measures-itself.md) inside the real webview.
- **Every push, too**: the built app imports a folder with the seventeen formats, by its own buttons, is killed in the middle and opened again. Everything must be
  there, and every original must have the same checksum.
- **In the servers there is no sound card.** There, a check plays to one that nobody hears, with the same clock, and records a file in the place of a microphone.
  Real cards, microphones and the sound of the computer are tried by a person.
- **Before each release**: the pipeline installs the `.exe`, `.msi`, `.deb`, `.AppImage` and the `.dmg` for Apple silicon, opens the installed app, lets it measure
  itself, checks that it remembers its settings and imports the same folder. The `.dmg` for Intel is opened by hand. What was not tried is said in the notes.

A branch that fails on one system is not merged, even when the fault looks like a problem of that system.
