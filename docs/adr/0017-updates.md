# 0017. Updates come from one signed list, by our own code

- **Date**: 2026-12-27
- **Phase**: 10
- **Status**: accepted

## Context

An app that replaces itself is the best way in for who wants to run something on every computer that has it. It is also the only way that most people get a correction. And the programs that it uses, such as
whisper.cpp, have corrections of their own, between two versions of the app.

## Decision

- **One list says everything**: `releases/stable.json` in this repository, with the version, the size and the checksum of each file. **It is signed with Ed25519**, and the public half of the key is inside the
  app. What is not in the list is never opened.
- **The signature is checked each time that the list is read**, also when it was kept on the disk, and the checksum of a file is checked when it arrives and again just before it is opened. A list older than the one
  that is known is refused.
- **It goes by the only door to the internet of the app**, so strict offline mode closes it and the page of privacy shows it. It asks once a day, and only gets the number of a version. The first run says so and has the
  switch.
- **Nothing is installed by itself.** The person says "when I close" or "now". The library is copied before.
- **On macOS** the new app is opened beside the old one, its signature is checked by the system, and the two change places. **On Windows** the installer does it. **On Linux** the AppImage is replaced, and the
  packages are updated by their own system.
- **Components** come as another entry of the same list, with the versions of the app that they were tried with. They live in the folder of the data, in one folder with all the programs, that is only used when each file is what
  arrived. When the app is updated, that folder leaves, because the new app brings its own.
- **Without the key in the code, nothing updates by itself**, and the page says it.

## Not chosen

- **The updater of Tauri.** It has its own way to the internet, that offline mode would not close and that the page of privacy would not show, and it does not know components.
- **A key of who signs the installers.** Certificates cost money and can change. This key is ours, costs nothing, and goes on being checked when there is no certificate.

## Consequences

- Who loses the key cannot publish updates any more: everyone has to download the app again. There is a copy of it in another place.
- A release has one step more, that signs the list after the files are public.
