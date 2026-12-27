#!/bin/sh
# Builds the static page (#23) into <out> (default: target/web-page). Needs the Rust target
# wasm32-unknown-unknown (rustup target add wasm32-unknown-unknown) and Python 3; nothing else.
# Usage: web/build.sh [out-dir]   (run from anywhere)
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
out=${1:-target/web-page}
# The page shows the commit that it was built from.
NC2SC_COMMIT=${NC2SC_COMMIT:-$(git rev-parse --short=12 HEAD)}
export NC2SC_COMMIT
# A small module, and no folder name of the build machine in it.
export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=symbols
RUSTFLAGS="--remap-path-prefix=$root=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup"
export RUSTFLAGS
cargo build -p nc2sc-web --release --target wasm32-unknown-unknown --target-dir target/web-build --locked
rm -rf "$out"
mkdir -p "$out"
cp target/web-build/wasm32-unknown-unknown/release/nc2sc_web.wasm web/page/* web/pictures/*.svg web/pictures/*.webp examples/part4/part4-cut.nc "$out/"
python3 -I web/stamp.py "$out" "$NC2SC_COMMIT"
python3 -I web/licences.py "$out/licences.txt"
if grep -rlaF -e "$HOME" "$out"; then
  echo "a path of this machine is in the files above" >&2
  exit 1
fi
wc -c "$out"/*
