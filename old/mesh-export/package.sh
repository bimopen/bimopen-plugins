#!/bin/sh
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2 -p mesh-export
mkdir -p "$OUT/mesh-export"
cp plugin.json "$OUT/mesh-export/"
cp "${CARGO_TARGET_DIR:-../../target}/wasm32-wasip2/release/mesh_export.wasm" "$OUT/mesh-export/mesh-export.wasm"
cp -r lang "$OUT/mesh-export/"
