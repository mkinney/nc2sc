#!/bin/sh
# Opens the demo's design (made by page.mjs) in SolidCraft's own command line, saves it again and
# exports its mesh, so that a design that SolidCraft does not read, or whose part is
# no solid for it, fails CI (#23, #50). SolidCraft (MIT OR Apache-2.0) runs as a separate program; its release is checked against the SHA-256 that GitHub
# lists (`gh release view v0.67.0 -R tangency-labs/solidcraft --json assets`). Linux x86_64 only.
# Usage: web/tests/solidcraft.sh <folder with part4-cut.sc and part4-cut.stl>
set -eu
cd "$1"
VERSION=0.67.0
SHA256=076366be33fae472c6a4ab91b7b465c89a1896c7c0a6c92b2fffb9cc0ad1d022
name=solidcraft-cli-$VERSION-linux-x86_64
tools=$(mktemp -d)
curl -fsSL --retry 3 -o "$tools/cli.tar.gz" \
  "https://github.com/tangency-labs/solidcraft/releases/download/v$VERSION/$name.tar.gz"
echo "$SHA256  $tools/cli.tar.gz" | sha256sum -c -
tar -xzf "$tools/cli.tar.gz" -C "$tools"
cli=$(find "$tools" -type f -name solidcraft-cli | head -n 1)
"$cli" run part4-cut.sc --out opened.stl --json-out opened.json
python3 -I - <<'EOF'
import json
import struct


def volume(path):
    """The volume that a binary STL encloses (mm3)."""
    with open(path, "rb") as f:
        data = f.read()
    n = struct.unpack_from("<I", data, 80)[0]
    total = 0.0
    for k in range(n):
        a, b, c = (struct.unpack_from("<3f", data, 84 + 50 * k + 12 * i) for i in (1, 2, 3))
        total += (
            a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
        ) / 6
    return n, total


ours, opened = volume("part4-cut.stl"), volume("opened.stl")
print(f"the page's STL: {ours[0]} triangles, {ours[1]:.2f} mm3")
print(f"SolidCraft's STL of the design: {opened[0]} triangles, {opened[1]:.2f} mm3")
with open("opened.json", encoding="utf-8") as f:
    total = json.load(f)["total"]
print("SolidCraft measures:", json.dumps(total))
assert ours[1] > 0 and abs(opened[1] - ours[1]) < 1e-3 * ours[1], "not the same part"
# A closed mesh has a volume; an open one is skipped (#50).
assert not total.get("open_bodies_skipped"), "SolidCraft takes the part as an open surface"
assert abs(total["volume_mm3"] - ours[1]) < 1e-3 * ours[1], "not the same volume"
EOF
