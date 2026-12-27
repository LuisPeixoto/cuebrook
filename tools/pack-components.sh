#!/usr/bin/env bash
# Puts each program that the app uses in a package of its own, for the list of updates (docs/releasing.md).
# Usage: tools/pack-components.sh <target triple> <folder>
set -euo pipefail
cd "$(dirname "$0")/.."
target="$1"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
case "$target" in
  aarch64-*) arch=aarch64 ;;
  *) arch=x86_64 ;;
esac
end=""
case "$target" in
  *apple*) system=macos ;;
  *windows*) system=windows; end=.exe ;;
  *) system=linux ;;
esac
version() { sed -n 's/^version=//p' "tools/build-$1.sh" | head -1; }
pack() {
  local id="$1" number="$2" work
  shift 2
  work="$(mktemp -d)"
  for name in "$@"; do
    local from="apps/desktop/src-tauri/binaries/$name-$target$end"
    if [ -f "$from" ]; then cp "$from" "$work/$name$end"; fi
  done
  # Python is on the three systems of the pipeline, and zip is not.
  python3 -I -c 'import sys, zipfile, pathlib
out, work = sys.argv[1:]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as pack:
    for path in sorted(pathlib.Path(work).iterdir()): pack.write(path, path.name)' \
    "$out/component-$id-$number-$system-$arch.zip" "$work"
  rm -rf "$work"
}
pack whisper "$(version worker)" cuebrook-worker cuebrook-worker-vulkan
pack llama "$(version writer)" cuebrook-writer cuebrook-writer-vulkan
pack sherpa "$(version voice)" cuebrook-voice
pack ffmpeg "$(version ffmpeg)" cuebrook-ffmpeg cuebrook-ffprobe cuebrook-ffmpeg-vaapi
ls -l "$out"
