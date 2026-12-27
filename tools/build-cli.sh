#!/usr/bin/env bash
# Builds the program for a terminal, that is also the box where the plugins run, and leaves it where the app takes it from.
# Usage: tools/build-cli.sh [target triple] [debug]
set -euo pipefail
cd "$(dirname "$0")/.."
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
profile=release
[ "${2:-}" = debug ] && profile=dev
cargo build -p cuebrook-cli --locked --profile "$profile" --target "$target"
folder="$(cargo metadata --no-deps --format-version 1 | node -pe 'JSON.parse(require("fs").readFileSync(0)).target_directory')"
[ "$profile" = dev ] && profile=debug
end=""
case "$target" in *windows*) end=.exe ;; esac
mkdir -p apps/desktop/src-tauri/binaries
cp "$folder/$target/$profile/cuebrook-cli$end" "apps/desktop/src-tauri/binaries/cuebrook-cli-$target$end"
ls -l "apps/desktop/src-tauri/binaries/cuebrook-cli-$target$end"
