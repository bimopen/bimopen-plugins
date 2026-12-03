#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/edit-cad/{plugin.json,edit-cad.wasm,icons,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/edit-cad"
cp plugin.json "$OUT/edit-cad/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/edit_cad.wasm" "$OUT/edit-cad/edit-cad.wasm"
cp -r icons "$OUT/edit-cad/"
cp -r lang "$OUT/edit-cad/"
