#!/bin/sh
# Prints the version and the SHA-256 of SolidCraft's newest release (no nightly, no prerelease), as
# GitHub lists them, for tools/gcode-rebuild/install-solidcraft.sh: CI runs the package's cases with it
# too, so that a release that no longer opens our designs is seen (#151). The digest comes from the same
# place as the file: it shows a broken or a changed download, not who made it.
# Needs gh with GH_TOKEN, any token that can read public repositories.
# Usage: newest-solidcraft.sh
# Provenance: our own script.
set -eu
found=$(gh api repos/tangency-labs/solidcraft/releases/latest --jq '
  (.tag_name | ltrimstr("v")) as $version
  | .assets[] | select(.name == "solidcraft-cli-\($version)-linux-x86_64.tar.gz")
  | "\($version) \(.digest | ltrimstr("sha256:"))"')
if ! printf '%s\n' "$found" | grep -qxE '[0-9]+(\.[0-9]+)+ [0-9a-f]{64}'; then
  echo "no command line with a SHA-256 in SolidCraft's newest release: '$found'" >&2
  exit 1
fi
echo "$found"
