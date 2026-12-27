#!/usr/bin/env bash
# Builds the program that knows voices (docs/adr/0011-voices.md) and puts it, with its small models, where Tauri looks for them.
# Usage: tools/build-voice.sh [target triple]. It needs CMake and a C++ compiler.
# The libraries of sherpa-onnx come ready, in the build without speech synthesis: that part links to espeak-ng, which is GPL.
set -euo pipefail

version=2.0.4
root="$(cd "$(dirname "$0")/.." && pwd)"
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
out="$root/apps/desktop/src-tauri/binaries"
work="${CUEBROOK_VOICE_WORK:-${XDG_CACHE_HOME:-$HOME/.cache}/cuebrook-voice}"
from=https://github.com/k2-fsa/sherpa-onnx/releases/download
exe=""
options=(-DCMAKE_BUILD_TYPE=Release)
case "$target" in
  x86_64-apple-darwin)
    build=osx-x64-static-no-tts-lib sum=97f297003df573949c1d0d51cf8770f14cd672b3b861e1d86ad9d2f36cd5201f
    options+=(-DCMAKE_OSX_ARCHITECTURES=x86_64 -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0) ;;
  aarch64-apple-darwin)
    build=osx-arm64-static-no-tts-lib sum=c59422852f4af8d8efbc797785b9e0c0b09c973b2fc01020b375f33b08e71d2c
    options+=(-DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0) ;;
  x86_64-pc-windows-msvc)
    build=win-x64-static-MT-Release-no-tts-lib sum=3cc576a557948d327cbc5fac0892917a5923fb59c9d1ed6b075398a092bbfaf1
    exe=".exe"; options+=(-A x64) ;;
  x86_64-unknown-linux-gnu)
    build=linux-x64-static-no-tts-lib sum=31bb4ea43502323c734f9203aa9ba3f15a6c605b8a9e303eabf9de36f310a562 ;;
  *) echo "There is no recipe for $target" >&2; exit 1 ;;
esac

# get <address> <file> <checksum>: brings a file once, and refuses one that is not the expected.
get() {
  local found
  [ -f "$work/$2" ] || { curl -fsSL --connect-timeout 30 --speed-limit 1000 --speed-time 60 --retry 5 -o "$work/$2.part" "$1" && mv "$work/$2.part" "$work/$2"; }
  if command -v sha256sum >/dev/null; then found="$(sha256sum "$work/$2" | cut -d' ' -f1)"; else found="$(shasum -a 256 "$work/$2" | cut -d' ' -f1)"; fi
  if [ "$found" != "$3" ]; then
    echo "$2 is not the expected file: $found" >&2
    rm -f "$work/$2"
    exit 1
  fi
}

mkdir -p "$out" "$work"
name="sherpa-onnx-v$version-$build"
source="https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v$version"
get "$from/v$version/$name.tar.bz2" "$name.tar.bz2" "$sum"
get "$source/sherpa-onnx/c-api/c-api.h" c-api.h 584fab7e0a2e5efc2655fcf181f5949bf2fb506fbec0994c042cdf57b3ed277b
get "$source/sherpa-onnx/c-api/cxx-api.h" cxx-api.h 2eb0ac8a50dc008fa352fb3c428c35d8e3459222aa9cbc5bdb1235add0d83e99
# The same version that is inside the libraries.
session=https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/include/onnxruntime/core/session
get "$session/onnxruntime_c_api.h" onnxruntime_c_api.h b69a133143c0da61782b2b02cc8a620d21ac139231fd211719776d10385135c1
get "$session/onnxruntime_cxx_api.h" onnxruntime_cxx_api.h c6bf005e4063b7db911d0a6b030452bcb9d4fc5e87530a39d94c4a5fcd311b61
get "$session/onnxruntime_cxx_inline.h" onnxruntime_cxx_inline.h 97f960b1bc4a372918893ef4c77102dee725ccfce0d76607f4570b03e7e28325
get "$session/onnxruntime_float16.h" onnxruntime_float16.h 88b242845d25981633a0bbd1c148e273cf8bfb016ea3f57c4af41a06530f72b0
get "$session/onnxruntime_ep_c_api.h" onnxruntime_ep_c_api.h db86df0f846b8d3bdbf429a5c76c5805293196575ca3c475878612591cd18e51
get "$session/onnxruntime_error_code.h" onnxruntime_error_code.h 5ce3b054e798eced8d14f5b86e98692fd33470463f96194ce0700a2d53dd8721
get "$from/speaker-segmentation-models/sherpa-onnx-pyannote-segmentation-3-0.tar.bz2" segments.tar.bz2 24615ee884c897d9d2ba09bb4d30da6bb1b15e685065962db5b02e76e4996488
get "$from/speech-enhancement-models/dpdfnet2_48khz_hr.onnx" clean.onnx 0b399f8a58dc4d70d8cd97541f5c39869406145193b957d00a03b66070944928
get "$from/audio-tagging-models/sherpa-onnx-ced-tiny-audio-tagging-2024-04-19.tar.bz2" sounds.tar.bz2 84baf315b57d61aa69480c4fee878dab54cbc7be3e877db334e65d8b087e23c3
get "$source/LICENSE" APACHE.txt cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30
get https://raw.githubusercontent.com/microsoft/onnxruntime/v1.28.2/LICENSE ONNX.txt 2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c

build="$work/build"
rm -rf "$build"
mkdir -p "$build/include/sherpa-onnx/c-api" "$build/models"
tar -xjf "$work/$name.tar.bz2" -C "$build"
tar -xjf "$work/segments.tar.bz2" -C "$build/models"
tar -xjf "$work/sounds.tar.bz2" -C "$build/models"
cp "$work/c-api.h" "$work/cxx-api.h" "$build/include/sherpa-onnx/c-api/"
cp "$work"/onnxruntime_*.h "$build/include/"
cmake -S "$root/voice" -B "$build/out" "-DVOICE_LIBS=$build/$name/lib" "-DVOICE_HEADERS=$build/include" "${options[@]}" >"$build/log" 2>&1 || { tail -40 "$build/log" >&2; exit 1; }
cmake --build "$build/out" --config Release --parallel "${CUEBROOK_BUILD_JOBS:-4}" >>"$build/log" 2>&1 || { tail -40 "$build/log" >&2; exit 1; }
cp "$(find "$build/out" -name "cuebrook-voice$exe" -type f | head -1)" "$out/cuebrook-voice-$target$exe"
# Small, and used by everyone: who speaks when, a voice without noise, and what else is heard.
cp "$build/models/sherpa-onnx-pyannote-segmentation-3-0/model.onnx" "$out/voice-segments.onnx"
cp "$work/clean.onnx" "$out/voice-clean.onnx"
cp "$build/models/sherpa-onnx-ced-tiny-audio-tagging-2024-04-19/model.int8.onnx" "$out/voice-sounds.onnx"
cp "$build/models/sherpa-onnx-ced-tiny-audio-tagging-2024-04-19/class_labels_indices.csv" "$out/voice-sounds.csv"
cat "$root/voice/NOTICE.txt" "$work/APACHE.txt" "$work/ONNX.txt" >"$out/VOICE-LICENCES.txt"
rm -rf "$build"
echo "cuebrook-voice-$target$exe"
