#!/bin/sh
# Installs SolidCraft's command line for Linux x86_64 into the given folder, checked against a pinned
# SHA-256: the same release and digest as web/tests/solidcraft.sh, and the oldest that the plugin takes
# (MIN_HOST_VERSION in plugin/src/manifest.rs; a test compares them), the newest stable release when it
# was pinned (#233). Move the three together, with sheet/tests/solidcraft.sh. SolidCraft
# (MIT OR Apache-2.0) runs as a separate program. Prints the program's path and, in GitHub Actions,
# adds its folder to PATH. Our own script, ported from CamCraftLabs tools/mold-make (#75).
# Another release: give its version and SHA-256 (plugin/ci/newest-solidcraft.sh prints the newest's).
# Usage: install-solidcraft.sh <folder> [<version> <sha256>]
set -eu

VERSION=0.77.0
SHA256=a08192e8cc7cf81939b4c66b193b2ed805a3ddeda1e28fc08987d38a5ba4c0f8

dest=${1:?usage: install-solidcraft.sh <folder> [<version> <sha256>]}
if [ $# -gt 1 ]; then
  VERSION=$2
  SHA256=${3:?a version needs its SHA-256}
fi
mkdir -p "$dest"
asset=solidcraft-cli-$VERSION-linux-x86_64.tar.gz
curl -fsSL --retry 3 -o "$dest/$asset" \
  "https://github.com/tangency-labs/solidcraft/releases/download/v$VERSION/$asset"
echo "$SHA256  $dest/$asset" | sha256sum -c - >&2
tar -xzf "$dest/$asset" -C "$dest"
rm "$dest/$asset"
bin=$(find "$dest" -type f -name solidcraft-cli | head -n 1)
if [ -z "$bin" ]; then
  echo "no solidcraft-cli in $asset" >&2
  exit 1
fi
chmod +x "$bin"
if [ -n "${GITHUB_PATH:-}" ]; then
  dirname "$bin" >> "$GITHUB_PATH"
fi
echo "$bin"
