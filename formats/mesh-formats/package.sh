#!/bin/sh
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2 -p mesh-formats
mkdir -p "$OUT/mesh-formats"
cp plugin.json "$OUT/mesh-formats/"
cp "${CARGO_TARGET_DIR:-../../target}/wasm32-wasip2/release/mesh_formats.wasm" "$OUT/mesh-formats/mesh-formats.wasm"
cp -r lang "$OUT/mesh-formats/"
