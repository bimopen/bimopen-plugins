#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/component-library/{plugin.json,component-library.wasm}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/component-library"
cp plugin.json "$OUT/component-library/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/component_library.wasm" "$OUT/component-library/component-library.wasm"
cp -r lang icons "$OUT/component-library/"
