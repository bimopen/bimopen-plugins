#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/gbxml-format/{plugin.json,gbxml-format.wasm,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2 -p gbxml-format
mkdir -p "$OUT/gbxml-format"
cp plugin.json "$OUT/gbxml-format/"
cp "${CARGO_TARGET_DIR:-../../target}/wasm32-wasip2/release/gbxml_format.wasm" "$OUT/gbxml-format/gbxml-format.wasm"
cp -r lang "$OUT/gbxml-format/"
