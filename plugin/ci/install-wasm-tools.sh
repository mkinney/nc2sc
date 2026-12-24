#!/bin/sh
# Installs wasm-tools (Bytecode Alliance, Apache-2.0 WITH LLVM-exception, MIT or Apache-2.0) for Linux
# x86_64 into the given folder, checked against a pinned SHA-256. It runs as a separate program and
# turns the plugin's module into a component. In GitHub Actions it is added to PATH.
# Usage: install-wasm-tools.sh <folder>
# Provenance: our own script.
set -eu
VERSION=1.243.0
SHA256=f261622f8015d38ebe9c3345cc2f7bb5de055d3a66ab44efdf78f11068ed9d9f
dest=${1:?usage: install-wasm-tools.sh <folder>}
mkdir -p "$dest"
name=wasm-tools-$VERSION-x86_64-linux
curl -fsSL --retry 3 -o "$dest/$name.tar.gz" \
  "https://github.com/bytecodealliance/wasm-tools/releases/download/v$VERSION/$name.tar.gz"
echo "$SHA256  $dest/$name.tar.gz" | sha256sum -c - >&2
tar -xzf "$dest/$name.tar.gz" -C "$dest"
rm "$dest/$name.tar.gz"
if [ -n "${GITHUB_PATH:-}" ]; then
  echo "$dest/$name" >> "$GITHUB_PATH"
fi
echo "$dest/$name/wasm-tools"
