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

## What later phases must keep

- **Keys** live in the store of the system, and never in logs, projects or messages (phase 3).
- **Models** are pinned by size and SHA-256, and checked when they arrive and when they are loaded (phase 3).
- **Speech is not an instruction.** Text inside a recording cannot give orders to a model that translates or reviews it (phases 4 and 9).
- **Voices** of real people are cloned only with a recorded consent (phase 8).
- **Plugins and the local API** have their own review before 1.0 (phase 10).
