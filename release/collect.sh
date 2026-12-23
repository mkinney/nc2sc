#!/bin/sh
# Checks that the archive of each system is in <out dir>/files, and writes SHA256SUMS beside them and
# the release text to <out dir>/release.md (#142). Original code.
# Usage: release/collect.sh <texts dir> <out dir>
set -eu
texts=$(cd "$1" && pwd)
cd "$2"
name=gcode-sim-$(cat "$texts/version")
set -- "$name-windows-x64.zip" "$name-macos-apple-silicon.tar.gz" "$name-macos-intel.tar.gz" \
  "$name-linux-x64.tar.gz"
for file in "$@"; do
  [ -s "files/$file" ] || { echo "files/$file is missing" >&2; exit 1; }
done
(cd files && sha256sum "$@" > SHA256SUMS)
count=$(find files -type f | wc -l)
[ "$count" -eq 5 ] || { echo "$count files, not the 4 archives and SHA256SUMS" >&2; exit 1; }
{
  cat "$texts/download.md"
  printf '\n## SHA-256\n\n```\n'
  cat files/SHA256SUMS
  printf '```\n\n## What it does\n'
  cat "$texts/changes.md"
} > release.md
cat release.md
