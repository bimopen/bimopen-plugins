#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/drawing-formats/{plugin.json,drawing-formats.wasm,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2 -p drawing-formats
mkdir -p "$OUT/drawing-formats"
cp plugin.json "$OUT/drawing-formats/"
cp "${CARGO_TARGET_DIR:-../../target}/wasm32-wasip2/release/drawing_formats.wasm" "$OUT/drawing-formats/drawing-formats.wasm"
cp -r lang "$OUT/drawing-formats/"
