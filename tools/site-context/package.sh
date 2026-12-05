#!/bin/sh
# Builds the plugin and assembles its folder: <out>/site-context/{plugin.json,site-context.wasm,lang}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/site-context"
cp plugin.json "$OUT/site-context/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/site_context.wasm" "$OUT/site-context/site-context.wasm"
cp -r lang "$OUT/site-context/"
