#!/bin/sh
# Builds gcode-sim for one system and packs it with the control facts, two examples and the texts
# (#142). On Windows it runs in Git's shell. Original code.
# Usage: release/pack.sh <system> <Rust target> <texts dir> <out dir>
set -eu
system=$1 target=$2 texts=$3 out=$4
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(cat "$texts/version")

# A path as the compiler writes it: on Windows C:\..., not the /c/... of Git's shell.
native() {
  if command -v cygpath > /dev/null; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

# No folder name of the build machine in the program.
flags="--remap-path-prefix=$(native "$root")=."
flags="$flags --remap-path-prefix=$(native "${CARGO_HOME:-$HOME/.cargo}")=/cargo"
flags="$flags --remap-path-prefix=$(native "${RUSTUP_HOME:-$HOME/.rustup}")=/rustup"
# On Windows, the C runtime is in the program: it starts without the Visual C++ package.
case $target in *-windows-msvc) flags="$flags -C target-feature=+crt-static" ;; esac
export RUSTFLAGS="$flags" CARGO_PROFILE_RELEASE_STRIP=symbols
cargo build --manifest-path "$root/Cargo.toml" --release --locked -p gcode-sim --bin gcode-sim \
  --target "$target" --target-dir "$root/target"

program=$root/target/$target/release/gcode-sim
if [ -f "$program.exe" ]; then program=$program.exe; fi
for folder in "$(native "$root")" "$(native "$HOME")"; do
  if grep -qaF -e "$folder" "$program"; then
    echo "a path of the build machine is in the program" >&2
    exit 1
  fi
done
case $target in
  *-windows-msvc)
    if grep -qai 'vcruntime[0-9]*\.dll' "$program"; then
      echo "the program needs the Visual C++ package" >&2
      exit 1
    fi ;;
  *-linux-musl)
    # On its own line, so that a readelf that is missing or fails ends the script here (#177).
    dynamic=$(readelf -d "$program")
    if printf '%s\n' "$dynamic" | grep NEEDED; then
      echo "the program needs the libraries above" >&2
      exit 1
    fi ;;
esac

name=gcode-sim-$version-$system
stage=$(mktemp -d)
mkdir -p "$stage/$name/data" "$out"
cp "$program" "$root/LICENSE" "$root/CHANGELOG.md" "$texts/licences.txt" "$stage/$name/"
cp "$texts/download.md" "$stage/$name/README.md"
cp -R "$root/data/ncfacts" "$stage/$name/data/"
# The same folders as in the repository, so that the commands of its pages work here too.
for file in caught-it/after.nc caught-it/tools.txt planted-mistakes/planted.nc planted-mistakes/tools.txt; do
  mkdir -p "$stage/$name/examples/$(dirname "$file")"
  cp "$root/examples/$file" "$stage/$name/examples/$file"
done
out=$(cd "$out" && pwd)
case $system in
  windows-*) (cd "$stage" && 7z a "$(native "$out")/$name.zip" "$name" > /dev/null) ;;
  *) tar -C "$stage" -czf "$out/$name.tar.gz" "$name" ;;
esac
rm -rf "$stage"
ls -l "$out"
