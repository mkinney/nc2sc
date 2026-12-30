#!/bin/sh
# Runs the script of a cut sheet in SolidCraft's own command line and compares the volume that
# SolidCraft measures with area times thickness from our report, so that a script that SolidCraft
# does not run, or that makes other pieces, fails CI (#24). SolidCraft (MIT OR Apache-2.0) runs as a
# separate program, the same pinned release as in web/tests/solidcraft.sh. Linux x86_64 only.
# Usage: sh sheet/tests/solidcraft.sh  (from the root of the repository)
set -eu
VERSION=0.77.0
SHA256=a08192e8cc7cf81939b4c66b193b2ed805a3ddeda1e28fc08987d38a5ba4c0f8
name=solidcraft-cli-$VERSION-linux-x86_64
tools=$(mktemp -d)
out=$(mktemp -d)
curl -fsSL --retry 3 -o "$tools/cli.tar.gz" \
  "https://github.com/tangency-labs/solidcraft/releases/download/v$VERSION/$name.tar.gz"
echo "$SHA256  $tools/cli.tar.gz" | sha256sum -c -
tar -xzf "$tools/cli.tar.gz" -C "$tools"
cli=$(find "$tools" -type f -name solidcraft-cli | head -n 1)
for part in plasma_plate_with_holes_mm plasma_plate_with_holes_control center_punch_before_profile; do
  cargo run -q --locked -p nc2sc-sheet -- "tests/fixtures/plasma/$part.nc" --control tormach-plasma \
    --thickness 3 --offset-path --out "$out" --format brief
  "$cli" run "$out/$part.sheet.solidcraft.json" --save "$out/$part.sc" --out "$out/$part.step" \
    --json-out "$out/$part.measured.json"
  test -s "$out/$part.sc"
  test -s "$out/$part.step"
  python3 -I - "$out/$part" <<'EOF'
import json
import sys

with open(sys.argv[1] + ".sheet.json", encoding="utf-8") as f:
    report = json.load(f)
with open(sys.argv[1] + ".measured.json", encoding="utf-8") as f:
    total = json.load(f)["total"]
kept = [p for p in report["pieces"] if p["kind"] != "scrap"]
ours = sum(p["area_mm2"] for p in kept) * report["thickness_mm"]
theirs = total["volume_mm3"]
print(f"{len(kept)} bodies, {ours:.2f} mm3; SolidCraft measures {theirs:.2f} mm3")
assert ours > 0 and abs(theirs - ours) < 1e-3 * ours, "not the same pieces"
EOF
done
