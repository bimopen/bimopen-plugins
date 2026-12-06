#!/bin/sh
# Builds the plugin and assembles its folder: <out>/alignment/{plugin.json,alignment.wasm,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/alignment"
cp plugin.json "$OUT/alignment/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/alignment.wasm" "$OUT/alignment/alignment.wasm"
cp -r lang "$OUT/alignment/"
