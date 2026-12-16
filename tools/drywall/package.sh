#!/bin/sh
# Builds the plugin and assembles its folder: <out>/drywall/{plugin.json,drywall.wasm,drywall-commands.wasm}.
set -e
cd "$(dirname "$0")"
OUT=${1:?output folder}
T=${CARGO_TARGET_DIR:-target}
cargo build --release --target wasm32-wasip2
CARGO_TARGET_DIR=$T/commands cargo build --release --target wasm32-wasip2 --no-default-features --features commands
mkdir -p "$OUT/drywall"
cp plugin.json "$OUT/drywall/"
cp "$T/wasm32-wasip2/release/drywall.wasm" "$OUT/drywall/"
cp "$T/commands/wasm32-wasip2/release/drywall.wasm" "$OUT/drywall/drywall-commands.wasm"
cp -r icons docs lang "$OUT/drywall/"
