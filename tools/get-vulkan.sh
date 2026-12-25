#!/usr/bin/env bash
# Downloads the Vulkan SDK of LunarG, needed only to build the worker for video cards, and prints its folder.
# It is for the servers of the project. Nothing of it ships with the app: only the loader of each computer is used.
set -euo pipefail

version=1.4.370.0
work="${CUEBROOK_VULKAN_WORK:-${RUNNER_TEMP:-${XDG_CACHE_HOME:-$HOME/.cache}}/vulkan-sdk}"
case "$(uname -s)" in
  Linux) file=vulkansdk-linux-x86_64-$version.tar.xz system=linux sha256=bb620dd5874ca198e07aebaff9a5824af6dc15074927dc93c43dc525bf42fdc4 ;;
  MINGW* | MSYS*) file=vulkansdk-windows-X64-$version.exe system=windows sha256=05b984f7279c82b5e4cee9db326ade1f759230fa07a37f5f1f486f158f3a4102 ;;
  *) echo "The build with Vulkan is for Windows and Linux" >&2; exit 1 ;;
esac
mkdir -p "$work"
work="$(cd "$work" && pwd)"
curl -fsSL --retry 5 -o "$work/$file" "https://sdk.lunarg.com/sdk/download/$version/$system/$file"
found="$(sha256sum "$work/$file" | cut -d' ' -f1)"
if [ "$found" != "$sha256" ]; then
  echo "The Vulkan SDK is not the expected one: $found" >&2
  exit 1
fi
if [ "$system" = linux ]; then
  tar -xJf "$work/$file" -C "$work"
  echo "$work/$version/x86_64"
else
  root="$(cygpath -w "$work/$version")"
  "$work/$file" --root "$root" --accept-licenses --default-answer --confirm-command install >&2
  cygpath -m "$root"
fi
rm -f "$work/$file"
