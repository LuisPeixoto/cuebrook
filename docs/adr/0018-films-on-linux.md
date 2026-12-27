# 0018. On Linux, the films reach the window by an address of this computer

- **Date**: 2026-12-27
- **Phase**: 10
- **Status**: accepted

## Context

The window asks for a film by an address of the app, `cuebrook://localhost/film/<id>`. On Windows and on macOS it plays. On Linux what plays a video is GStreamer, outside of the
page, and it only knows addresses of the web: every film failed, whatever its format, and the light preview was all that anyone saw. A piece of a finished video could not be
watched at all. It was measured in WebKitGTK 2.50: the address of the app fails, and one of `127.0.0.1` plays and jumps.

## Decision

- **Only on Linux**, the app opens a small server for the films, at a port that the system chooses.
- **It listens only to 127.0.0.1**, and is asked by that name. Another name that leads there is refused.
- **Its address has a secret** of 256 bits, made at each opening. Only the window has it, and it is written nowhere.
- **It gives, and never takes**: `GET` alone, of a film of the library by its number or of the piece that was just made. A path has no way in.
- **The policy of the window lets it play from there, and nothing else**: pictures, code and commands still come only from the app.
- **When it does not start, the light preview is there**, as before.
- **An AppImage has only the light preview**, and says so. It carries the window of the system it was built on, and not GStreamer: the part that reads H.264 there is under the GPL,
  and this project does not ship what it cannot license. Asking such a window for a film stopped it for ever.

## Not chosen

- **Giving the whole film to the page as one object.** It plays, and a film of an hour would be in memory.
- **Only the light preview.** It is a picture each time, without movement between them.

## Consequences

- The reader of requests is the one of the [local API](0015-local-api.md), with its tests. The local API stays off, and this server knows none of its routes.
- Another program of the same person that finds the secret in the memory of the app could read a film that this person can already open.
- When WebKitGTK plays addresses of the app, this goes away.
