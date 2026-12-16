#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/vegetation/{plugin.json,vegetation.wasm,assets}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/vegetation"
cp plugin.json "$OUT/vegetation/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/vegetation.wasm" "$OUT/vegetation/"
cp -r assets thumbs icons lang "$OUT/vegetation/"
