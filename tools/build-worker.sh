#!/usr/bin/env bash
# Builds the program that runs Whisper models (docs/adr/0006-engine-process.md) and puts it where Tauri looks for it.
# Usage: tools/build-worker.sh [target triple] [vulkan|metal]. It needs CMake and a C++ compiler.
# Without the second word it is the build for the processor, that every computer runs. On Apple silicon it can use the card too.
# With vulkan it is another program, beside the first, and needs the Vulkan SDK. Metal by name is only to try the card of a Mac with Intel.
set -euo pipefail

version=1.9.6
sha256=7ab15dc88022d2425ad94dcffd8abbf1b6d7018089b4e48d6b40780738e0b445
root="$(cd "$(dirname "$0")/.." && pwd)"
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
out="$root/apps/desktop/src-tauri/binaries"
work="${CUEBROOK_WORKER_WORK:-${XDG_CACHE_HOME:-$HOME/.cache}/cuebrook-worker}"
card="${2:-}"
name="cuebrook-worker${card:+-$card}"
metal=OFF
if [ "$target" = aarch64-apple-darwin ] || [ "$card" = metal ]; then metal=ON; fi
exe=""
options=(-DCMAKE_BUILD_TYPE=Release "-DGGML_METAL=$metal" -DGGML_METAL_EMBED_LIBRARY=ON)
if [ "$card" = vulkan ]; then options+=(-DGGML_VULKAN=ON); fi
case "$target" in
  x86_64-apple-darwin) options+=(-DCMAKE_OSX_ARCHITECTURES=x86_64 -DCMAKE_SYSTEM_PROCESSOR=x86_64 -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0) ;;
  aarch64-apple-darwin) options+=(-DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_SYSTEM_PROCESSOR=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0) ;;
  x86_64-pc-windows-msvc) exe=".exe"; options+=(-A x64) ;;
  x86_64-unknown-linux-gnu) ;;
  *) echo "There is no recipe for $target" >&2; exit 1 ;;
esac

mkdir -p "$out" "$work"
archive="$work/whisper-$version.tar.gz"
[ -f "$archive" ] || curl -fsSL --connect-timeout 30 --speed-limit 1000 --speed-time 60 --retry 5 -o "$archive" "https://github.com/ggml-org/whisper.cpp/archive/refs/tags/v$version.tar.gz"
if command -v sha256sum >/dev/null; then found="$(sha256sum "$archive" | cut -d' ' -f1)"; else found="$(shasum -a 256 "$archive" | cut -d' ' -f1)"; fi
if [ "$found" != "$sha256" ]; then
  echo "The source of whisper.cpp is not the expected one: $found" >&2
  exit 1
fi

# Short, because the shaders are built by a project inside a project, and Windows stops at 260 characters.
build="$work/${card:-cpu}"
rm -rf "$build"
mkdir -p "$build/source"
tar -xzf "$archive" -C "$build/source" --strip-components=1
cmake -S "$root/worker" -B "$build/out" "-DWHISPER_SOURCE=$build/source" "${options[@]}" >"$build/log" 2>&1 || { tail -40 "$build/log" >&2; exit 1; }
cmake --build "$build/out" --config Release --target cuebrook-worker --parallel "${CUEBROOK_BUILD_JOBS:-4}" >>"$build/log" 2>&1 || { tail -40 "$build/log" >&2; exit 1; }
cp "$(find "$build/out" -name "cuebrook-worker$exe" -type f | head -1)" "$out/$name-$target$exe"
# The detector of speech (Silero, MIT). It is small and every task uses it, so it ships with the app.
voice="$work/ggml-silero-v6.2.0.bin"
[ -f "$voice" ] || curl -fsSL --connect-timeout 30 --speed-limit 1000 --speed-time 60 --retry 5 -o "$voice" https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin
if command -v sha256sum >/dev/null; then found="$(sha256sum "$voice" | cut -d' ' -f1)"; else found="$(shasum -a 256 "$voice" | cut -d' ' -f1)"; fi
if [ "$found" != 2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987 ]; then
  echo "The detector of speech is not the expected one: $found" >&2
  exit 1
fi
cp "$voice" "$out/voice.bin"
cp "$build/source/LICENSE" "$out/WHISPER-LICENCE.txt"
rm -rf "$build"
echo "$name-$target$exe"
