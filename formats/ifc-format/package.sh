#!/bin/sh
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2 -p ifc-format
mkdir -p "$OUT/ifc-format"
cp plugin.json "$OUT/ifc-format/"
cp "${CARGO_TARGET_DIR:-../../target}/wasm32-wasip2/release/ifc_format.wasm" "$OUT/ifc-format/ifc-format.wasm"
cp -r lang "$OUT/ifc-format/"
