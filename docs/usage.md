# gcode-sim usage

[README](../README.md) · from CamCraftLabs `docs/tools/gcode-sim.md`

Reads a posted 3-axis milling program for a named control, removes material from a stock block with the program's tools, and shows what the program actually cuts before any metal is cut. It reports rapids that cut stock, cuts with the spindle stopped and steep feed plunges. It writes the machined part as STL and 3MF. With a model it gives the deviation: the worst over-cut and the worst material left, the program lines that cause them, pass or fail at a tolerance, and a colour map (PLY and 3MF, a colour on each vertex). Level 1 of CamCraftLabs#668; the decisions are in [docs/decisions/668-gcode-sim.md](decisions/668-gcode-sim.md). To report a problem, read [REPORTING.md](REPORTING.md) first.

```sh
cargo run --release -- part.nc --control tormach --stock 101.6,76.2,19.05 \
    --model part.stl --tol 0.05 --res 0.1 --facts data/ncfacts --out sim/ --format brief
# a STEP model needs the optional STEP reader:
cargo run --release --features step -- part.nc --control haas --stock model,2,0.5 --model part.step
```

- `--control`: `linuxcnc`, `tormach`, `fanuc`, `centroid` or `haas`. The control changes what the program cuts in a few places (arc centre modes, the G98 return level, the repeat word of a cycle, the arc radius check); each rule has its manual page in the report.
- `--stock`: a size `X,Y,Z` in mm (centred on X0 Y0, top at Z0), a box `xmin,ymin,zmin,xmax,ymax,zmax`, or `model,XY,TOP` (the model's box grown by the margins).
- `--tools`: one line a tool, `<T> <flat|ball|bull|drill|chamfer> <diameter> [r=<corner>] [angle=<deg>]`, and `units mm` or `units inch` lines. A tool that is not in the table is read from CamCraft's tool comment, for example `(T31 ... - BULL-NOSE D0.25 R0.003)`; a drill or chamfer comment gives its angle only as `<N>deg` in the name. A tap is `<T> tap <diameter> drill=<tap drill>`, or a comment such as `(T51 1/4-20 tap - TAP D0.25)` whose thread is in the tap drill table of `src/threads.rs`.
- `--drill-angle <deg>`, `--spot-angle <deg>`: the point angle to assume for a drill or a spot drill whose comment gives a diameter and no angle (for example 118 and 90; 135 is usual for harder material). A drill is a spot drill when its comment has the word `spot`. Off unless given: such a tool then has no shape, and that is an error. An angle in the comment or in `--tools` always wins, and each tool cut with an assumed angle is a warning (`assumed-angle`). No angle is assumed for a drill whose comment writes its angle in another form (`135°`) or names a tap or a thread. When several comments describe one tool, an angle given in any of them wins over an assumed one; comments that disagree on the kind, the diameter or a given angle give no tool (`tool-comments-disagree`, an error) until `--tools` names it.
- Taps: a tap removes nothing in the simulation. A tap that stays in a hole already cut is a warning (`thread-not-shown`). A tap that goes into uncut metal (no hole, a hole smaller than its tap drill, a tap deeper than the hole, or any move to the side through metal), or where the grid is too coarse to see the hole, is an error (`tap-into-metal`). A tap that cuts its thread at rapid or with the spindle stopped is an error as for any cut (`rapid-into-stock`, `cut-spindle-off`), and so is a tap feeding down with no metal within its diameter (`tap-cuts-nothing`: the hole is larger than the tap).
- `--model`: STL (binary or text), or STEP with `--features step`. `--model-units` and `--model-offset X,Y,Z` place it in the program's work coordinates.
- `--facts`: the ncfacts folder; a G or M code that the control's facts do not name is reported.
- `--other-setup xmin,ymin,xmax,ymax` (mm, repeatable): another setup removes the uncut stock in this rectangle. See below.
- `--probe X,Y`: prints the top of that column and the program line that last cut it.

Exit status 0: no error and the deviation within tolerance; 1: an error or out of tolerance; 2: a usage or input error.

## How the deviation is measured

The stock is a Z-dexel grid: one material column for each XY cell. For each column, gcode-sim takes the top of its material and measures the distance to the nearest model surface. The point is an over-cut when it lies inside the model and material left when it lies outside. Model material that is gone above the top is an over-cut too, so a deep gouge is found when its floor is near another surface of the model. A wall is found to within half a cell, so use a resolution no larger than the tolerance.

The stock must hold the model: when the model reaches out of it by more than the tolerance, the run fails (`model-outside-stock`). Check `--stock` and `--model-offset` then.

Material over the model that the program never cut fails the run, because a missing operation looks exactly like that. When another setup removes it, name its rectangle with `--other-setup`; the report lists each rectangle and how many columns it excused (`uncut_columns_excluded`). Inside a rectangle, an over-cut and material left by a cut of this program still fail.

## Limits

3 axes with a vertical tool only (no undercut, T-slot or side cutter); cutter compensation, G10, G52, G68, G92, scaling, polar coordinates, subprograms, macro statements, probing moves and any other G code that gcode-sim does not interpret are not applied, and each is an error where it appears, so the run cannot pass; on FANUC and Haas a length without a decimal point is an error, because the control may read `Z-5` as 0.005 mm; a G28, G30 or G53 move of X or Y with Z below the stock top is an error; all work offsets are taken as one zero; the tool holder and shank are not checked. A STEP model read with `--features step` is meshed to within a tenth of `--tol` of its curved faces, so a round wall reads right at the tolerance; the number of mesh steps each way is limited on a freeform, cone, sphere or torus face, so a very large one can be further off. An STL model is compared as it is: export it with a chord error well below `--tol`, because coarse facets show as a false deviation on round walls and can hide a real one.
