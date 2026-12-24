#!/bin/sh
# Builds the game for the browser into a folder: crates/game/web/build.sh <folder>
# Needs the wasm-bindgen program of the version in Cargo.lock, on the PATH or named by WASM_BINDGEN.
set -eu
out=${1:?where to?}
here=$(cd "$(dirname "$0")" && pwd)
cargo build -p game --bin game --profile web --target wasm32-unknown-unknown
"${WASM_BINDGEN:-wasm-bindgen}" --target web --no-typescript --out-name game --out-dir "$out" \
  "${CARGO_TARGET_DIR:-$here/../../../target}/wasm32-unknown-unknown/web/game.wasm"
# The page counts the download against the size it will have unpacked.
bytes=$(wc -c < "$out/game_bg.wasm" | tr -d ' ')
sed "s/__BYTES__/$bytes/" "$here/index.html" > "$out/index.html"
cp "$here/../assets/BarlowCondensed-Black.ttf" "$out/loud.ttf"
cp "$here/../assets/BarlowCondensed-Medium.ttf" "$out/plain.ttf"
