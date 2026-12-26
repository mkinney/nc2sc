#!/bin/sh
# Makes every page and picture of the demos again. Run it from any folder.
# The programs are examples: a page with findings is the expected result, not a failure.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --example job-card
card() { ./target/release/examples/job-card --facts data/ncfacts "$@"; }
e=examples

python3 $e/compare-with-model/make_model.py $e/compare-with-model/first-part.stl

card $e/lost-model/bracket.nc --control fanuc --tools $e/lost-model/tools.txt \
    --stock -60,-42,-12,60,42,0 --title "Bracket, from its program only" --out $e/lost-model/out
card --jobs $e/job-library/jobs.txt --out $e/job-library/out
card $e/before-you-rerun/cover.nc --control tormach --also haas --tools $e/before-you-rerun/tools.txt \
    --stock -38.1,-25.4,0,38.1,25.4,15.875 --title "Cover, on 0.625 inch stock" --out $e/before-you-rerun/out
card $e/compare-with-model/first-part.nc --control fanuc --tools $e/compare-with-model/tools.txt \
    --stock -50,-30,0,50,30,20 --model $e/compare-with-model/first-part.stl --tol 0.1 \
    --title "First part, against its model" --out $e/compare-with-model/out
# Test part 4 from its program only; its README compares it with the STEP model. The drill angles
# are those that the web page assumes (#54).
card $e/part4/part4-cut.nc --control tormach --drill-angle 118 --spot-angle 90 \
    --stock -50.8,-31.75,-19.05,50.8,31.75,0 --title "Test part 4, from its program" --out $e/part4/out
for p in before after; do
    card $e/caught-it/$p.nc --control fanuc --tools $e/caught-it/tools.txt \
        --stock -50,-30,0,50,30,20 --title "Island, $p" --out $e/caught-it/out
done
# First as it is (no unit), then with the unit that the drawing gives.
card $e/planted-mistakes/planted.nc --control haas --tools $e/planted-mistakes/tools.txt \
    --stock 76.2,50.8,12.7 --title "Planted mistakes, no unit given" --out $e/planted-mistakes/out
card $e/planted-mistakes/planted.nc --control haas --tools $e/planted-mistakes/tools.txt --units inch \
    --stock 76.2,50.8,12.7 --title "Planted mistakes, read in inches" --out $e/planted-mistakes/out-inch
card $e/two-controls/arc.nc --control fanuc --also linuxcnc --tools $e/two-controls/tools.txt \
    --stock 60,40,10 --title "One arc, two controls" --out $e/two-controls/out

# .gitignore leaves the meshes out, except the bracket's.
