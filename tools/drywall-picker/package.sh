#!/bin/sh
# Builds the drywall system picker (command plugin): <out>/drywall-picker/{plugin.json,drywall-picker.wasm}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/drywall-picker"
cp plugin.json "$OUT/drywall-picker/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/drywall_picker.wasm" "$OUT/drywall-picker/drywall-picker.wasm"
cp -r lang "$OUT/drywall-picker/"
