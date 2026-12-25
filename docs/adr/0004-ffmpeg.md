# 0004. FFmpeg is built by this project, as a separate LGPL program with no network

**Status:** accepted, phase 2.

## Situation

Everything that reads or writes media goes through FFmpeg. It has to work on a clean computer, without conflicting with the MIT licence of Cuebrook, on three
systems. Ready-made builds differ in version, options and licence, many are GPL, and none covers the three systems with the same options.

## Decision

- `tools/build-ffmpeg.sh` builds `ffmpeg` and `ffprobe` from the official source, **pinned by version and SHA-256**, with the same options everywhere.
- **LGPL 2.1 or later**: no `--enable-gpl`, no `--enable-nonfree`, and no external library.
- **No network and no way around it**: `--disable-network`, and only the `file` and `pipe` protocols. A media file can never make the app open a connection.
- **Only the formats of the requirements**: demuxers that point to other files (playlists, concatenation) are left out, so a file cannot make FFmpeg read another.
- They ship as `cuebrook-ffmpeg` and `cuebrook-ffprobe`, **separate programs** beside the app, and are never linked to it. The app runs them with fixed arguments, a limit of time and a limit of output, and
  never through a shell.
- The build is kept in the cache of the pipeline and made again when the script changes.

H.264, H.265 and AV1 are only decoded here. Encoding them is decided in phase 7, with the encoders of each system.

## Cost

A build of some minutes the first time, and a new version to follow when FFmpeg fixes a fault. AV1 has no decoder without an external library, so its audio is
read and its picture waits for phase 7.
