#!/usr/bin/env bash
# Builds the example plugins, checks each one in the box where it runs, and leaves them in plugins/dist.
# It needs: rustup target add wasm32-wasip1. CUEBROOK_CLI is the program that checks, or it is built here.
set -euo pipefail
cd "$(dirname "$0")/.."
work="${CUEBROOK_PLUGINS_WORK:-target/plugins}"
cli="${CUEBROOK_CLI:-}"
if [ -z "$cli" ]; then
  cargo build -p cuebrook-cli
  cli="$(cargo metadata --no-deps --format-version 1 | node -pe 'JSON.parse(require("fs").readFileSync(0)).target_directory')/debug/cuebrook-cli"
fi
rm -rf plugins/dist
mkdir -p plugins/dist
for name in final-cut wind libretranslate; do
  CARGO_TARGET_DIR="$work" cargo build --release --locked --target wasm32-wasip1 --manifest-path "plugins/$name/Cargo.toml"
  cp "$work/wasm32-wasip1/release/$name.wasm" "plugins/$name/plugin.wasm"
  version="$(node -p "require('./plugins/$name/plugin.json').version")"
  "$cli" plugin pack "plugins/$name" --out "plugins/dist/$name-$version.cueplugin" ${CUEBROOK_PLUGIN_KEY:+--key "$CUEBROOK_PLUGIN_KEY"}
  # The service is not asked in a check, so its plugin says that it did not answer, and that is right.
  if [ "$name" != libretranslate ]; then "$cli" plugin check "plugins/dist/$name-$version.cueplugin"; fi
done
