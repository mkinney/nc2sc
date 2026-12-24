#!/bin/sh
# The version, the release text and the licences of the downloads (#142). Fails when the crates do
# not have one version, when the tag is not that version, or when CHANGELOG.md has no part for it.
# Usage: release/texts.sh <out dir> <musl licence file> [tag]   Original code.
set -eu
out=$1 musl=$2 tag=${3:-}
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
for manifest in convert plugin sheet web; do
  other=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/$manifest/Cargo.toml" | head -n 1)
  if [ "$other" != "$version" ]; then
    echo "gcode-sim is version $version and $manifest is $other: give them one version" >&2
    exit 1
  fi
done
if [ -n "$tag" ] && [ "$tag" != "v$version" ]; then
  echo "the tag is $tag and the crates are version $version" >&2
  exit 1
fi
printf '%s\n' "$version" > "$out/version"

# The part of CHANGELOG.md under `## <version>`, up to the next version.
awk -v head="## $version" '$0 == head { on = 1; next } /^## / { on = 0 } on' "$root/CHANGELOG.md" > "$out/changes.md"
if ! grep -q '[^[:space:]]' "$out/changes.md"; then
  echo "CHANGELOG.md has no part '## $version'" >&2
  exit 1
fi
sed "s/@VERSION@/$version/g" "$root/release/download.md" > "$out/download.md"

python3 -I "$root/web/licences.py" "$out/licences.txt" gcode-sim x86_64-pc-windows-msvc \
  aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-musl
grep -qi 'permission is hereby granted' "$musl"
{
  printf '\n%s\n' "=============================================================================="
  echo "musl libc, in the Linux program only (the licence file of Debian's package):"
  echo
  cat "$musl"
} >> "$out/licences.txt"
echo "nc2sc $version"
