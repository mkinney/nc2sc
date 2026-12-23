#!/bin/sh
# Unpacks the one archive of <dist dir> into the new folder <work dir> and starts its program there
# (#142): it says its version, a good program passes, and a program with a planted mistake fails on
# the right line. Original code. Usage: release/try.sh <dist dir> <version> <work dir>
set -eu
dist=$(cd "$1" && pwd) version=$2 work=$3
mkdir "$work"
cd "$work"
set -- "$dist"/gcode-sim-*
[ $# -eq 1 ] || { echo "$# archives in $dist, not one" >&2; exit 1; }
case $1 in
  *.zip) 7z x "$1" > /dev/null ;;
  *) tar -xzf "$1" ;;
esac
cd gcode-sim-*/

said=$(./gcode-sim --version | tr -d '\r')
echo "$said"
[ "$said" = "gcode-sim $version" ]

# Its own options come after the common ones; the exit status is kept in $status.
check() {
  status=0
  ./gcode-sim "$@" --facts data/ncfacts --out result --format brief > said.txt || status=$?
  cat said.txt
}
check examples/caught-it/after.nc --control fanuc --tools examples/caught-it/tools.txt \
  --stock "-50,-30,0,50,30,20"
[ "$status" -eq 0 ]
grep -q '^verdict: PASS' said.txt
[ -s result/after.part.stl ]
[ -s result/after.part.3mf ]

check examples/planted-mistakes/planted.nc --control haas --units inch \
  --tools examples/planted-mistakes/tools.txt --stock "76.2,50.8,12.7"
[ "$status" -eq 1 ]
grep -q '^  line 15 Error rapid-into-stock:' said.txt
grep -q '^verdict: FAIL' said.txt
rm said.txt
echo "the program works on this system"
