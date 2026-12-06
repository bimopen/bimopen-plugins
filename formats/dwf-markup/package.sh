#!/bin/sh
# Builds the plugin and assembles its folder: <out>/dwf-markup/{plugin.json,dwf-markup.wasm,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/dwf-markup"
cp plugin.json "$OUT/dwf-markup/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/dwf_markup.wasm" "$OUT/dwf-markup/dwf-markup.wasm"
cp -r lang "$OUT/dwf-markup/"
