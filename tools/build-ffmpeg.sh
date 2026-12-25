#!/usr/bin/env bash
# Builds the ffmpeg and ffprobe that ship with the app (docs/adr/0004-ffmpeg.md) and puts them where Tauri looks for them.
# They are named cuebrook-ffmpeg and cuebrook-ffprobe because the packages of Linux put them in /usr/bin, beside the ones of the system.
# Usage: tools/build-ffmpeg.sh [target triple]. On Windows it runs inside MSYS2, with the MinGW compiler.
set -euo pipefail

version=9.0.3
sha256=ca9648b3add91f598ae8fecdddc18d8e58adc210efff22fd14a3ed39664aa7da
root="$(cd "$(dirname "$0")/.." && pwd)"
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
out="$root/apps/desktop/src-tauri/binaries"
work="${CUEBROOK_FFMPEG_WORK:-${XDG_CACHE_HOME:-$HOME/.cache}/cuebrook-ffmpeg}"
exe=""
case "$target" in *windows*) exe=".exe" ;; esac

mkdir -p "$out" "$work"
archive="$work/ffmpeg-$version.tar.xz"
[ -f "$archive" ] || curl -fsSL --retry 5 -o "$archive" "https://ffmpeg.org/releases/ffmpeg-$version.tar.xz"
if command -v sha256sum >/dev/null; then found="$(sha256sum "$archive" | cut -d' ' -f1)"; else found="$(shasum -a 256 "$archive" | cut -d' ' -f1)"; fi
if [ "$found" != "$sha256" ]; then
  echo "The source of FFmpeg is not the expected one: $found" >&2
  exit 1
fi

demuxers=mp3,wav,w64,aiff,flac,aac,ogg,asf,mov,matroska,avi,mpegps,mpegts,mpegvideo,caf,au
audio=mp1,mp1float,mp2,mp2float,mp3,mp3float,aac,aac_latm,ac3,eac3,dca,flac,alac,opus,vorbis,wmav1,wmav2,wmapro,wmalossless,wmavoice,amrnb,amrwb,gsm_ms,adpcm_ms,adpcm_ima_wav,adpcm_ima_qt,pcm_alaw,pcm_mulaw,pcm_u8,pcm_s8,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be,pcm_bluray,pcm_dvd
video=h264,hevc,vp8,vp9,mpeg1video,mpeg2video,mpeg4,msmpeg4v1,msmpeg4v2,msmpeg4v3,h263,wmv1,wmv2,wmv3,vc1,theora,mjpeg,prores,dnxhd,dvvideo,cinepak,indeo5,rawvideo
parsers=aac,aac_latm,ac3,dca,flac,h263,h264,hevc,mjpeg,mpeg4video,mpegaudio,mpegvideo,opus,vc1,vorbis,vp8,vp9
options=(
  --disable-everything --disable-autodetect --disable-doc --disable-debug --disable-network --disable-avdevice --disable-ffplay
  --enable-static --disable-shared --enable-pthreads
  --enable-protocol=file,pipe
  "--enable-demuxer=$demuxers" "--enable-decoder=$audio,$video" "--enable-parser=$parsers"
  --enable-encoder=flac,pcm_s16le,pcm_f32le,mjpeg --enable-muxer=flac,wav,pcm_s16le,pcm_f32le,image2pipe,mjpeg,null
  --enable-filter=aresample,aformat,anull,null,format,scale,pan,atrim,trim,fps,thumbnail,select
)
case "$target" in
  x86_64-apple-darwin) options+=(--arch=x86_64 --enable-cross-compile --target-os=darwin "--cc=clang -arch x86_64" --extra-cflags=-mmacosx-version-min=13.0 --extra-ldflags=-mmacosx-version-min=13.0) ;;
  aarch64-apple-darwin) options+=(--arch=arm64 --enable-cross-compile --target-os=darwin "--cc=clang -arch arm64" --extra-cflags=-mmacosx-version-min=13.0 --extra-ldflags=-mmacosx-version-min=13.0) ;;
  # w32threads, so the programs need no DLL of MinGW beside them.
  x86_64-pc-windows-msvc) options+=(--arch=x86_64 --target-os=mingw32 --disable-pthreads --enable-w32threads --extra-ldflags=-static) ;;
  x86_64-unknown-linux-gnu) options+=(--extra-ldflags=-static-libgcc) ;;
  *) echo "There is no recipe for $target" >&2; exit 1 ;;
esac

build="$work/$version-$target"
rm -rf "$build"
mkdir -p "$build"
tar -xJf "$archive" -C "$build" --strip-components=1
cd "$build"
./configure "${options[@]}" >configure.log 2>&1 || { tail -40 configure.log ffbuild/config.log >&2; exit 1; }
if ! grep -q "License: LGPL version 2.1 or later" configure.log; then
  echo "The licence of this build is not the LGPL" >&2
  exit 1
fi
jobs="$(getconf _NPROCESSORS_ONLN 2>/dev/null || nproc)"
make -j"$jobs" >make.log 2>&1 || { tail -40 make.log >&2; exit 1; }
for program in ffmpeg ffprobe; do
  cp "$program$exe" "$out/cuebrook-$program-$target$exe"
  strip "$out/cuebrook-$program-$target$exe" 2>/dev/null || true
done
cp COPYING.LGPLv2.1 "$out/FFMPEG-LICENCE.txt"
cd "$root" && rm -rf "$build"
ls -lh "$out"
