# Security policy

## Reporting a vulnerability

**Please do not open a public issue.** Use GitHub's private reporting:
<https://github.com/LuisPeixoto/cuebrook/security/advisories/new>

Include a description, the steps to reproduce it, and the version and operating system. We answer as soon as we can, keep you informed while it is fixed,
and credit you unless you prefer otherwise.

## Supported versions

While the project is below 1.0, only the latest release receives security fixes.

## Principles the code follows

- **Local by default.** The app opens no connection by itself. Anything that leaves the computer needs a choice, and the screen shows it.
- **Files are untrusted.** Media, subtitles, projects and settings are validated and limited in size. They never contain code that runs.
- **The window has few powers.** It can call only the commands it needs, loads nothing from the internet and has a strict content policy.
- **Originals are read, never written.**

## How transcription keeps them

- **One door to the internet.** Every connection goes through one crate, only by HTTPS except to this same computer. Strict offline mode closes it, and the page of
  privacy lists what went through it.
- **Keys** live in the keychain of the system. No command gives one back to the window, and a test looks for the key in every file the app writes, also when the
  service repeats it in an error.
- **Models** are pinned by revision, size and SHA-256. The sum is checked when a file arrives and when you ask; the size, each time it is used. A model you import
  has no known sum: import only from who you trust.
- **An engine is a program apart**, with limits of time and of output. A model that breaks it takes down a task, and not the app.
- **What an engine or a service answers is untrusted**: it is limited, parsed, and shown as text.
- **Spending has a limit** for each service and month, checked before anything is sent.

## Voices and recordings

- **Nothing is recorded without a click**, a mark stays in sight while it happens, and the start asks if everyone knows.
- **Recordings and live text** stay in the data folder and in the folder of the project. No sound goes to an outside service while it is recorded.
- **Voice signatures** are off until a person turns them on for a project. They stay in the library of this computer, they are in no shared project, and one
  button erases them. A backup of the whole library has them, as it has everything else.
- **No voice is cloned.** Dubbing uses ready voices, and every file says in its metadata that a machine made the voice.
- **A fake microphone** exists for the checks. It works only while the app checks itself, so a variable of the system cannot give a person's session another sound.

## A model that reads a text

- **Speech is not an instruction.** What was said goes to a model as plain text, never as a mark of the conversation, and before the task. Tests have orders hidden in the speech.
- **What a model answers is untrusted.** Each answer has a form that is parsed, numbers of passages are checked, a name that is not in the text is dropped, and nothing enters a text without a
  person.
- **A text leaves this computer only after a question**, with what goes, to whom and the estimate. The limit of the month is checked before.
- **The index of meanings** stays in the library of this computer, and is not in a project that is shared.

## What later phases must keep

- **Plugins and the local API** have their own review before 1.0 (phase 10).
