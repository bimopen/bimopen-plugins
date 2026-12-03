#!/bin/sh
# Builds the plugin and assembles its folder for a plugins folder: <out>/drywall/{plugin.json,drywall.wasm,icons,docs}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
cargo build --release --target wasm32-wasip2
mkdir -p "$OUT/drywall"
cp plugin.json "$OUT/drywall/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip2/release/drywall.wasm" "$OUT/drywall/"
cp -r icons docs "$OUT/drywall/"
