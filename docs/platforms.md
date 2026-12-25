# Windows, macOS and Linux

Cuebrook must work the same on the three systems from the first release. This page says what that means and how it is checked.

## What is supported

| System | Minimum | Webview | Installers |
|---|---|---|---|
| Windows | 10 (22H2), x86-64 | WebView2 (Chromium) | `.exe`, `.msi` |
| macOS | 13, Apple silicon; Intel where possible | WKWebView (Safari) | `.dmg` for each processor |
| Linux | Ubuntu 22.04 or equivalent, x86-64 | WebKitGTK 4.1 | `.AppImage`, `.deb`, `.rpm` |

## Where they differ, and the rule for each case

| Difference | Rule |
|---|---|
| Three webviews draw the interface | Only web features present in all three; native controls restyled by the kit; the app measures itself in each one |
| Codecs of video | Never assumed. The file is tried at import, and a light preview is made when the system cannot play it |
| Audio, in and out | Played and recorded in Rust: WASAPI, CoreAudio, and PipeWire, PulseAudio or ALSA. The window only shows the position |
| Sound of the system | WASAPI loopback, ScreenCaptureKit, PipeWire monitor. Proven on each system before a screen promises it |
| Acceleration of models | Metal, CUDA and Vulkan are separate workers. The CPU one is always there |
| Encoders of video | VideoToolbox, Media Foundation, NVENC, Quick Sync, AMF, VAAPI: detected by trying, with software as fallback |
| Keys and passwords | Credential Manager, Keychain, Secret Service. When Linux has none, the app says so and does not keep the key |
| Paths, case and line endings | One function for paths; no names that differ only by case; LF in text files, through `.gitattributes` |
| Files in use on Windows | New file, then swap, with retries. The same code runs on the three |
| Shortcuts | One table: ⌘ on macOS, Ctrl on Windows and Linux |
| Window | Controls on the side each system expects; scaling from 100% to 200%; several monitors |
| Fonts | Archivo is in the package; other alphabets come from the system |
| Small main stack on Windows | Long work and large parsers run on threads with their own stack |

## How it is checked

- **Every push**: format, lints, types, tests and build on the three systems, and the built app opens on each one and
  [measures its own screens](adr/0003-the-app-measures-itself.md) inside the real webview.
- **From phase 2**: an end-to-end run imports files, closes the app and opens it again.
- **Before each release**: the installers are installed and opened, and what was not tried is said in the notes.

A branch that fails on one system is not merged, even when the fault looks like a problem of that system.
