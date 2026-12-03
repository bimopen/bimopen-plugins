#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/export-db/{plugin.json,export-db.wasm,icons,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/export-db"
cp plugin.json "$OUT/export-db/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/export_db.wasm" "$OUT/export-db/export-db.wasm"
cp -r icons "$OUT/export-db/"
cp -r lang "$OUT/export-db/"
