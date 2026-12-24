#!/bin/sh
# Makes the rebuilt models of gcode-sim (CamCraftLabs#668, level 2) in SolidCraft and checks them.
# For each case: gcode-sim writes the command script, solidcraft-cli runs it to a design (.sc) and a
# STEP and an STL file, the volume is compared with the simulated one, and gcode-sim runs the program
# again with one of the two files as its model. Our own script, ported from CamCraftLabs (#75).
#
# Usage: check.sh OUT
# Needs: target/release/gcode-sim built with `--features step` (GCODE_SIM=<path> overrides it) and
# solidcraft-cli on PATH (SOLIDCRAFT=<command> overrides it; install-solidcraft.sh in this folder
# installs the version of the CI lane on Linux).
set -eu
out=${1:?usage: check.sh OUT}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$(dirname "$0")/../.."
SC=${SOLIDCRAFT:-solidcraft-cli}
SIM=${GCODE_SIM:-target/release/gcode-sim}

# The STEP reader meshes round walls to 0.1 mm or 0.3 rad, so the comparison with the model has a
# wider tolerance than the rebuild, which is checked to 0.05 mm before it goes to SolidCraft.
MODEL_TOL=0.15

# The volume of a wall is only as good as the grid: at the default 0.1 mm the simulation of the Labs
# test part (inch sizes) is 0.4 % under the exact volume of its outlines; at 0.05 and 0.03 mm it is
# within 0.15 %.
RES=0.05

# The file that gcode-sim compares with: step or stl.
MODEL=step

# check PROGRAM CONTROL STOCK [gcode-sim options]
check() {
  program=$1
  control=$2
  stock=$3
  shift 3
  name=$(basename "$program" .nc)
  "$SIM" "$program" --control "$control" --stock "$stock" "$@" --rebuild --res "$RES" \
    --format brief --out "$out"
  "$SC" run "$out/$name.solidcraft.json" --param-check strict --quiet \
    --out "$out/$name.step" --out "$out/$name.stl" --save "$out/$name.sc" --json-out "$out/$name.measure.json"
  python3 tools/gcode-rebuild/volume.py "$out/$name.report.json" "$out/$name.measure.json"
  mkdir -p "$out/compare"
  "$SIM" "$program" --control "$control" --stock "$stock" "$@" --format brief \
    --model "$out/$name.$MODEL" --tol "$MODEL_TOL" --out "$out/compare"
}

check tools/gcode-rebuild/plate.nc linuxcnc -30,-20,-10,30,20,0 \
  --tools tools/gcode-rebuild/plate.tools
# The STEP reader refuses three of the drill points of this plate, one of them of a hole in no
# pattern (#140). The STL file shows each hole in its place too.
MODEL=stl
check tools/gcode-rebuild/holes.nc linuxcnc -40,-30,-10,40,30,0 \
  --tools tools/gcode-rebuild/plate.tools
MODEL=step
check tests/fixtures/testpart/linuxcnc/linuxcnc.nc linuxcnc 0,0,-9.525,50.8,38.1,0
check tests/fixtures/testpart/haas/haas.nc haas 0,0,-9.525,50.8,38.1,0
