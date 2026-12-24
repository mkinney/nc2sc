#!/bin/sh
# Builds the package folder of the SolidCraft plugin (#22):
#   <out>/plugin.json     the manifest (made by nc2sc-plugin-manifest)
#   <out>/nc2sc.wasm      the WebAssembly component
#   <out>/icons/*.svg     the icon of the importer
#   <out>/tests/          the cases and their programs (a release leaves them out)
# The folder is what `solidcraft-cli plugin check|test` take. Needs the Rust target
# wasm32-unknown-unknown and wasm-tools 1.243.0 on PATH (plugin/ci/install-wasm-tools.sh).
# Usage: plugin/package.sh <out folder>   (run from anywhere)
# Provenance: our own script.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:?usage: package.sh <out folder>}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$root"
if [ -n "$(ls -A "$out")" ] && [ ! -f "$out/plugin.json" ]; then
  echo "$out has other files in it: give an empty folder or an older package" >&2
  exit 1
fi

# A small module, and no folder name of the build machine in it (as web/build.sh).
export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_PROFILE_RELEASE_STRIP=symbols
RUSTFLAGS="--remap-path-prefix=$root=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup" \
  cargo build -p nc2sc-plugin --lib --release --target wasm32-unknown-unknown --target-dir target/plugin-build --locked

rm -rf "$out/plugin.json" "$out/nc2sc.wasm" "$out/icons" "$out/tests"
mkdir -p "$out/icons" "$out/tests"
wasm-tools component new target/plugin-build/wasm32-unknown-unknown/release/nc2sc_plugin.wasm -o "$out/nc2sc.wasm"
wasm-tools validate "$out/nc2sc.wasm"
cargo run -q -p nc2sc-plugin --bin nc2sc-plugin-manifest --locked > "$out/plugin.json"
cp plugin/icons/*.svg "$out/icons/"

# The cases, our own programs, and the programs of the examples (each has its origin in its folder).
cp plugin/package-tests/*.json plugin/package-tests/*.nc plugin/package-tests/*.ngc plugin/package-tests/*.tap "$out/tests/"
cp examples/lost-model/bracket.nc examples/compare-with-model/first-part.nc examples/before-you-rerun/cover.nc \
  examples/caught-it/before.nc examples/caught-it/after.nc examples/planted-mistakes/planted.nc \
  examples/two-controls/arc.nc examples/job-library/programs/hole-work.nc examples/job-library/programs/slots.nc \
  examples/part4/part4-cut.nc tests/fixtures/testpart/haas/haas.nc "$out/tests/"
# One byte over the 16 MiB that nc2sc takes, a long surfacing program, and one of the most moves that
# nc2sc takes; all too big to keep in git.
head -c 16777217 /dev/zero | tr '\0' ' ' > "$out/tests/too-large.nc"
sh plugin/ci/surface.sh > "$out/tests/surface.nc"
sh plugin/ci/pecks.sh > "$out/tests/pecks.nc"
cp plugin/ci/surface.json plugin/ci/pecks.json "$out/tests/"

if grep -rlaF -e "$HOME" "$out"; then
  echo "a path of this machine is in the files above" >&2
  exit 1
fi
wc -c "$out/plugin.json" "$out/nc2sc.wasm"
