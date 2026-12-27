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

# The libraries go inside the programs. All of them are free to use and to give away: BSD, MIT, and the LGPL of FFmpeg itself.
# AV1 is read by dav1d and written by SVT-AV1, MP3 is written by LAME, and the headers only say how to talk to the cards of NVIDIA.
sources=(
  "dav1d-1.6.0.tar.xz bf6e056c1260cd0de03bacc41a49c738809750c7c3544ec2629070dc512562b7 https://downloads.videolan.org/pub/videolan/dav1d/1.6.0/dav1d-1.6.0.tar.xz"
  "SVT-AV1-v4.3.0.tar.gz 95ce8fc2381ba707e65ac8b9b2e165915bfbe9cd4d2f7b0f58d64ce31bd98f6d https://gitlab.com/AOMediaCodec/SVT-AV1/-/archive/v4.3.0/SVT-AV1-v4.3.0.tar.gz"
  "lame-4.1.tar.gz 9e429838b6f7d222c1c8b13aba22adf51a3dbb5e85ef835a1a9dc3d17967bb11 https://downloads.sourceforge.net/project/lame/lame/4.1/lame-4.1.tar.gz"
  "nv-codec-headers-12.2.72.0.tar.gz c295a2ba8a06434d4bdc5c2208f8a825285210d71d91d572329b2c51fd0d4d03 https://github.com/FFmpeg/nv-codec-headers/releases/download/n12.2.72.0/nv-codec-headers-12.2.72.0.tar.gz"
)
sum_of() { if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }
for source in "${sources[@]}"; do
  read -r name sum address <<<"$source"
  [ -f "$work/$name" ] || curl -fsSL --retry 5 -o "$work/$name" "$address"
  if [ "$(sum_of "$work/$name")" != "$sum" ]; then
    echo "$name is not the expected one: $(sum_of "$work/$name")" >&2
    exit 1
  fi
done

jobs="${CUEBROOK_BUILD_JOBS:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || nproc)}"
libs="$work/libs-$target"
arch="${target%%-*}"
flags=""
cmake_target=()
meson_target=()
lame_target=()
case "$target" in
  *-apple-darwin)
    clang_arch="${arch/aarch64/arm64}"
    flags="-arch $clang_arch -mmacosx-version-min=13.0"
    cmake_target=("-DCMAKE_OSX_ARCHITECTURES=$clang_arch" -DCMAKE_OSX_DEPLOYMENT_TARGET=13.0 -DCMAKE_SYSTEM_NAME=Darwin "-DCMAKE_SYSTEM_PROCESSOR=$clang_arch")
    lame_target=("--host=$arch-apple-darwin")
    cat >"$work/cross-$target.txt" <<CROSS
[binaries]
c = ['clang', '-arch', '$clang_arch']
ar = 'ar'
strip = 'strip'
[built-in options]
c_args = ['-mmacosx-version-min=13.0']
c_link_args = ['-mmacosx-version-min=13.0']
[host_machine]
system = 'darwin'
cpu_family = '$arch'
cpu = '$arch'
endian = 'little'
CROSS
    meson_target=(--cross-file "$work/cross-$target.txt")
    ;;
  *windows*) cmake_target=(-G "MSYS Makefiles") ;;
esac
unpack() {
  rm -rf "$work/lib-build" && mkdir -p "$work/lib-build"
  tar -xf "$work/$1" -C "$work/lib-build" --strip-components=1
  cd "$work/lib-build"
}
run() { "$@" >"$work/lib.log" 2>&1 || { tail -60 "$work/lib.log" >&2; exit 1; }; }
if [ ! -f "$libs/ready-1" ]; then
  rm -rf "$libs"
  mkdir -p "$libs"
  unpack dav1d-1.6.0.tar.xz
  run meson setup out --prefix="$libs" --libdir=lib --buildtype=release --default-library=static -Denable_tools=false -Denable_tests=false ${meson_target[@]+"${meson_target[@]}"}
  run ninja -C out -j "$jobs" install
  unpack SVT-AV1-v4.3.0.tar.gz
  run cmake -S . -B out ${cmake_target[@]+"${cmake_target[@]}"} -DCMAKE_BUILD_TYPE=Release "-DCMAKE_INSTALL_PREFIX=$libs" -DCMAKE_INSTALL_LIBDIR=lib -DBUILD_SHARED_LIBS=OFF -DBUILD_APPS=OFF -DBUILD_TESTING=OFF -DSVT_AV1_LTO=OFF
  run cmake --build out --parallel "$jobs"
  run cmake --install out
  unpack lame-4.1.tar.gz
  run env CFLAGS="-O2 $flags" LDFLAGS="$flags" ./configure "--prefix=$libs" --disable-shared --enable-static --disable-frontend --disable-decoder ${lame_target[@]+"${lame_target[@]}"}
  run make -j"$jobs" install
  unpack nv-codec-headers-12.2.72.0.tar.gz
  run make "PREFIX=$libs" install
  cd "$root" && rm -rf "$work/lib-build"
  touch "$libs/ready-1"
fi
export PKG_CONFIG_PATH="$libs/lib/pkgconfig"
export PKG_CONFIG_LIBDIR="$PKG_CONFIG_PATH"

demuxers=mp3,wav,w64,aiff,flac,aac,ogg,asf,mov,matroska,avi,mpegps,mpegts,mpegvideo,caf,au,srt,ass,webvtt,rawvideo,pcm_s16le,pcm_f32le
audio=mp1,mp1float,mp2,mp2float,mp3,mp3float,aac,aac_latm,ac3,eac3,dca,flac,alac,opus,vorbis,wmav1,wmav2,wmapro,wmalossless,wmavoice,amrnb,amrwb,gsm_ms,adpcm_ms,adpcm_ima_wav,adpcm_ima_qt,pcm_alaw,pcm_mulaw,pcm_u8,pcm_s8,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be,pcm_bluray,pcm_dvd
video=h264,hevc,libdav1d,vp8,vp9,mpeg1video,mpeg2video,mpeg4,msmpeg4v1,msmpeg4v2,msmpeg4v3,h263,wmv1,wmv2,wmv3,vc1,theora,mjpeg,prores,dnxhd,dvvideo,cinepak,indeo5,rawvideo
parsers=aac,aac_latm,ac3,av1,dca,flac,h263,h264,hevc,mjpeg,mpeg4video,mpegaudio,mpegvideo,opus,vc1,vorbis,vp8,vp9
encoders=flac,pcm_s16le,pcm_s24le,pcm_f32le,aac,libmp3lame,mjpeg,libsvtav1,rawvideo,movtext,subrip,ass,ssa,webvtt
muxers=flac,wav,mp3,ipod,mp4,mov,matroska,webm,pcm_s16le,pcm_f32le,rawvideo,image2pipe,mjpeg,null
picture=null,format,scale,fps,thumbnail,select,trim,setpts,setsar,overlay,transpose,hflip,vflip,rotate,crop,pad,split,concat
sound=aresample,aformat,anull,pan,atrim,asetpts,volume,volumedetect,loudnorm,dynaudnorm,acompressor,alimiter,agate,equalizer,highpass,lowpass,afftdn,anlmdn,arnndn,deesser,adeclick,adeclip,silencedetect,silenceremove,amix,adelay,atempo,apad,afade,asplit,astats,ebur128,sidechaincompress,aloop
case "$target" in
  *-apple-darwin) encoders+=,h264_videotoolbox,hevc_videotoolbox ;;
  *windows*) encoders+=,h264_mf,hevc_mf,h264_nvenc,hevc_nvenc ;;
  *linux*) encoders+=,h264_nvenc,hevc_nvenc ;;
esac
options=(
  --disable-everything --disable-autodetect --disable-doc --disable-debug --disable-network --disable-avdevice --disable-ffplay
  --enable-static --disable-shared --enable-pthreads
  --enable-protocol=file,pipe
  "--pkg-config-flags=--static" "--extra-cflags=-I$libs/include" "--extra-ldflags=-L$libs/lib"
  --enable-libdav1d --enable-libsvtav1 --enable-libmp3lame
  "--enable-demuxer=$demuxers" "--enable-decoder=$audio,$video,subrip,ass,ssa,webvtt,movtext" "--enable-parser=$parsers"
  "--enable-encoder=$encoders" "--enable-muxer=$muxers"
  --enable-bsf=aac_adtstoasc,h264_mp4toannexb,hevc_mp4toannexb,extract_extradata,vp9_superframe,av1_metadata,h264_metadata,hevc_metadata,dump_extradata
  "--enable-filter=$picture,$sound"
)
case "$target" in
  x86_64-apple-darwin) options+=(--arch=x86_64 --enable-cross-compile --target-os=darwin "--cc=clang -arch x86_64" --extra-cflags=-mmacosx-version-min=13.0 --extra-ldflags=-mmacosx-version-min=13.0 --enable-videotoolbox) ;;
  aarch64-apple-darwin) options+=(--arch=arm64 --enable-cross-compile --target-os=darwin "--cc=clang -arch arm64" --extra-cflags=-mmacosx-version-min=13.0 --extra-ldflags=-mmacosx-version-min=13.0 --enable-videotoolbox) ;;
  # w32threads, so the programs need no DLL of MinGW beside them.
  # The encoder of Media Foundation does not compile without Direct3D 11, that is loaded only when it is used.
  x86_64-pc-windows-msvc) options+=(--arch=x86_64 --target-os=mingw32 --disable-pthreads --enable-w32threads --extra-ldflags=-static --enable-mediafoundation --enable-d3d11va --enable-ffnvcodec --enable-nvenc) ;;
  x86_64-unknown-linux-gnu) options+=(--extra-ldflags=-static-libgcc --enable-ffnvcodec --enable-nvenc) ;;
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
make -j"$jobs" >make.log 2>&1 || { tail -40 make.log >&2; exit 1; }
for program in ffmpeg ffprobe; do
  cp "$program$exe" "$out/cuebrook-$program-$target$exe"
  strip "$out/cuebrook-$program-$target$exe" 2>/dev/null || true
done
# On Linux the cards of Intel and AMD are reached by a library of the system. A program that needs it does not start where it is missing, so
# it is another one, that is only used after it proved itself.
case "$target" in
  *linux*)
    unset PKG_CONFIG_LIBDIR
    ./configure "${options[@]}" --enable-vaapi --enable-encoder=h264_vaapi,hevc_vaapi --enable-filter=hwupload --disable-ffprobe >configure.log 2>&1 || { tail -40 configure.log ffbuild/config.log >&2; exit 1; }
    make -j"$jobs" ffmpeg >make.log 2>&1 || { tail -40 make.log >&2; exit 1; }
    cp ffmpeg "$out/cuebrook-ffmpeg-vaapi-$target"
    strip "$out/cuebrook-ffmpeg-vaapi-$target"
    ;;
esac
{
  printf 'FFmpeg %s is under the GNU Lesser General Public License, version 2.1 or later, and so is LAME 4.1. The text is below.\n' "$version"
  printf 'dav1d 1.6.0 (BSD 2-Clause, VideoLAN and dav1d authors) and SVT-AV1 4.3.0 (BSD 3-Clause Clear, Alliance for Open Media) are inside it.\n'
  printf 'The sources and the recipe: https://github.com/LuisPeixoto/cuebrook/blob/main/tools/build-ffmpeg.sh\n\n'
  cat COPYING.LGPLv2.1
} >"$out/FFMPEG-LICENCE.txt"
cd "$root" && rm -rf "$build"
ls -lh "$out"
