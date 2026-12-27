# Updates and uninstalling

## New versions

*Settings, Updates*. Once a day the app asks whether there is a new version. It only gets a number, and sends nothing. You can turn it off there, or in the first run, and strict offline mode closes it too.

When there is one, you download it, and choose **Install when closing** or **Restart and install**. Its signature is checked before it opens, and your library is copied before.

| How you installed it | How it is updated |
|---|---|
| `.dmg`, `.exe`, `.msi`, `.AppImage` | By the app |
| `.deb`, `.rpm` | Download the new package. The page says so |

If the app is in a place where you cannot write, or was opened from inside the `.dmg`, it cannot replace itself: move it to *Applications*.

**A copy that you built yourself, or a version made before there was a key to sign with, does not update itself.** The page says it, and has a button for the versions.

## Components

whisper.cpp, llama.cpp, sherpa-onnx, FFmpeg and the glossary of geopolitics can be updated between two versions of the app. A new one only comes when it was tried with your version, and is used the next time that the app opens.

## Computers without internet

[The full installation](../releasing.md#the-full-installation) is a folder with the installer and the models. In the first run, or in *Models*, use **Use the models that were found** or **I already have the models in a folder**. Each file is checked before it is used.

## Uninstall

*Settings, Privacy and storage, Uninstall*. You choose what stays: the projects, the glossaries and styles, the models and the keys. A backup can be made before. **The original video and audio are never erased.**

- On macOS the app goes to the bin. When the system does not let it, the app is shown for you to drag.
- On Windows the uninstaller opens.
- On Linux the AppImage is erased. A package is removed by the system: `sudo apt remove cuebrook` or `sudo dnf remove cuebrook`.

What you keep is in the folder of the data, and comes back when you install it again.
