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
- `--tools`: one line a tool, `<T> <flat|ball|bull|drill|chamfer> <diameter> [r=<corner>] [angle=<deg>]`, and `units mm` or `units inch` lines. A tool that is not in the table is read from CamCraft's tool comment, for example `(T31 ... - BULL-NOSE D0.25 R0.003)`; a drill or chamfer comment gives its angle only as `<N>deg` in the name. A tap has no shape: its moves are not simulated, an error ([#59](https://github.com/mkinney/nc2sc/issues/59)). A tool with no shape (no table entry and no usable comment) is an error that names it (`tool-unknown`), once per tool, when it moves, and also when it is only in a canned cycle or a tapping code that moves nothing, such as a `G84` with no axis word or a block with only R; a cycle with no tool loaded is the same error as the moves before the first tool change ([#63](https://github.com/mkinney/nc2sc/issues/63)).
- `--drill-angle <deg>`, `--spot-angle <deg>`: the point angle to assume for a plain drill or spot drill whose comment gives no angle (for example 118 and 90; 135 is usual for harder material). Off unless given: such a tool then has no shape, and that is an error. An angle in the comment (`<N>deg` in the name) or in `--tools` always wins. Every tool with an assumed angle is listed in one warning (`assumed-angle`) and in the report's `run.assumed_angles`, which is never cut. The engine refuses an angle that is not above 0 and below 180.
  - **The grammar of a plain drill** (`src/plain_drill.rs`, the one place): an angle is assumed only for a tool comment `(T<n> <name> - DRILL D<size>)`, exactly `DRILL D<size>` after the last ` - ` with nothing after the size, whose name has only these words (any case): the tool number `T<n>`; the size again (`6`, `0.201`, `.25` or `1/4`, with or without `mm`, `in` or `"`, that agrees with D in the program's unit: rounded half away from zero to D's decimals, it is D, and D rounded to its decimals is the size, compared exactly with no tolerance: `1/4` and D0.25, `13/64` and D0.2031, `6mm` and D0.2362 in G20, `3/2` and D2, but not `3/2` and D1, `2999999/2000000` and D2, nor `6in` and D6 in G21; a number too long to compare exactly does not agree); and the words drill, spot, deep, stub, jobber, carbide, hss, cobalt, coated, mm, in and inch (a unit word must be the program's unit). A name with `spot` is a spot drill. Any other word or sign anywhere in the comment (a tap, a thread size, a reamer, a countersink, a centre drill, an angle in any notation, another size, `DRILL-TAP`) assumes nothing: the tool is an error, as without the option.
  - **A tool that taps takes no assumed angle**: a plain drill used in a tapping cycle (G74, G84, and the rigid tapping codes of the control: G33.1 on LinuxCNC and PathPilot, G84.2 and G84.3 on FANUC, G174, G184, G155 and G164 on Haas), with the code on its line or with the cycle still in force from an earlier block, also after a tool change, is an error that names the tool (`assumed-angle-tapping`).
  - Several comments of one tool: the tool takes its shape from its comments only when every one says the same tool (kind, diameter and angle, each rounded once to 0.000001), and an angle is assumed only when they all are the same plain drill. **Closed by default:** every other comment that holds the tool's number anywhere (a `T` not after a letter, or `TOOL`, `TOOL NO` or `TOOL NUMBER`, in any case, then any characters that are not letters or digits, then the number: `( T8 tap)`, `(T/8 tap)`, `(TOOL8 ...)`, `(T8M6 ...)`, `(Tool No. 8)`, `(M6 tap T8)`, `(OPERATION: M6x1-6H T8)`) must be on the allow list (`src/plain_drill.rs`), else it counts as one that cannot be read and nothing is assumed. This holds for every kind of comment: in brackets, an unclosed `(` to the end of the line, and `;` to the end of the line; the list has bracketed forms only, so `; T8 M6 tap` blocks the assumption as `(T8 M6 tap)` does. The list has one form besides the tool comment: an operation header `(OPERATION: <digits> <name> - DRILL - <offset>)` whose name has only `T<n>` and the words above, such as `(OPERATION: 13 Spot T8 - DRILL - G54)`. The offset is a work offset: `G54` to `G59`, `G59.1` to `G59.3`, `G54.1 P1` to `P500`, `G154 P1` to `P99` or `G54 P1` to `P12`. Any other word, size, tolerance or thread (`tap`, `M6x1-6H`, `1/4-20`, `118`) assumes nothing. Comments that differ, or one that cannot be read beside one that can, give the tool no shape, an error (`tool-comments-disagree`) that says which of the two it is and quotes them (at most 80 characters of each; at most 19 tools one by one, then one line for the rest), until `--tools` names the tool. A tool that taps and has a plain drill comment (by this grammar, or by main's before #62, which compared sizes in floating point, so `(T8 3/2 drill - DRILL D1)` counts) is also `assumed-angle-tapping`, whatever its other comments say; both are reported when the tool moves or is in a cycle.
- `--model`: STL (binary or text), or STEP with `--features step`. `--model-units` and `--model-offset X,Y,Z` place it in the program's work coordinates.
- `--facts`: the ncfacts folder; a G or M code that the control's facts do not name is reported.
- `--other-setup xmin,ymin,xmax,ymax` (mm, repeatable): another setup removes the uncut stock in this rectangle. See below.
- `--probe X,Y`: prints the top of that column and the program line that last cut it.

Exit status 0: no error and the deviation within tolerance; 1: an error or out of tolerance, or a rebuilt model that is not the whole cut; 2: a usage or input error.

## Rebuild an editable model

```sh
cargo run --release -- part.nc --control linuxcnc --stock 0,0,-9.525,50.8,38.1,0 \
    --rebuild --out sim/ --format brief
solidcraft-cli run sim/part.solidcraft.json --save part.sc --out part.step
```

`--rebuild` turns a 2.5D program back into features and writes them as a SolidCraft command script. The second command makes the design (`.sc`), where each feature can be edited, and a STEP file. The features are:

- *Floors*: each flat floor is a sketch and a cut (`Face`, `Step` or `Pocket`), with lines and true arcs and the islands that stay standing. The outline comes from the tool paths, not from the grid, so it has the exact sizes of the program. A round pocket is a `Bore`.
- *Holes*: each place that a drill or a cone tool goes straight down, with its point angle. Pecks are one hole.

Each name has the program lines that cut the feature. Curves that differ by less than 0.4 of `--tol` become one, so the rounding of a program does not make extra corners.

The features are then compared with the simulation, column by column. A column may differ by the width of one cell at a wall and by `--tol` in Z. What does not fit in these features is listed with its tool and lines ("not rebuilt"), in the output, in the report (`rebuild`) and in the script's note; the verdict is then FAIL and the exit status 1. Ball-nose surfaces, chamfers along an edge, the corner radius of a bull-nose tool and ramps that stay in the part are in this group. So is a floor smaller than four cells: it gets no feature, but its columns still count, so the run fails, unless it is within one cell of a deeper feature; use a finer `--res` to rebuild it. When the stock is less than one full cell wide in X or Y, it cannot be compared: the run stops with an error (exit status 2) that asks for a finer `--res`. A program with errors is rebuilt too, with a warning in the script's note.

A CI lane runs the scripts of three programs in SolidCraft and compares the STEP files with the programs (`tools/gcode-rebuild/check.sh`). The decision is in [docs/decisions/75-rebuild-port.md](decisions/75-rebuild-port.md).

## How the deviation is measured

The stock is a Z-dexel grid: one material column for each XY cell. For each column, gcode-sim takes the top of its material and measures the distance to the nearest model surface. The point is an over-cut when it lies inside the model and material left when it lies outside. Model material that is gone above the top is an over-cut too, so a deep gouge is found when its floor is near another surface of the model. A wall is found to within half a cell, so use a resolution no larger than the tolerance. Far from zero in X or Y, where the numbers of an STL file are coarse, a grid too fine for them is refused with the smallest `--res` that works (0.03125 mm at 40,000 mm), also when no STL is written. Far from zero in Z, the tops in the STL and 3MF are rounded to STL numbers (0.004 mm apart at 40,000 mm), and material thinner than one such step is written one step high; only a film under 0.0005 mm is left out, as everywhere.

The stock must hold the model: when the model reaches out of it by more than the tolerance, the run fails (`model-outside-stock`). Check `--stock` and `--model-offset` then.

Material over the model that the program never cut fails the run, because a missing operation looks exactly like that. When another setup removes it, name its rectangle with `--other-setup`; the report lists each rectangle and how many columns it excused (`uncut_columns_excluded`). Inside a rectangle, an over-cut and material left by a cut of this program still fail.

## Rotation, mirror, polar coordinates and scaling

gcode-sim moves the path to where the control puts it, arcs and drilling cycles included, and says in a note (`transform`) what it applied.

| | FANUC | Haas | Centroid |
|---|---|---|---|
| Rotation | `G68 X Y R`, `G69` | `G68 X Y R`, `G69` | error |
| Mirror | `G51.1 X Y`, `G50.1 X Y` | `G101 X0. Y0.`, `G100 X0. Y0.` | a negative I or J on `G51` |
| Polar coordinates | `G16`, `G15` | error | error |
| Scaling | `G51 X Y Z P`, `G50` | `G51 X Y Z P`, `G50` | `G51 X Y Z I J K`, `G50` |

On LinuxCNC and PathPilot each of these codes that starts one is an error.

Each of these is an error, so the run cannot pass:

- two transforms at the same time (a mirror of the second axis is allowed), and a start code in G91;
- a rotation or polar coordinates outside G17, and a change of the plane under them;
- a word that the control would take from a setting: `G68` with no R, `G51` with no P, a P with no decimal point;
- G28, G30, G53 and a work offset under a rotation, mirror or scaling;
- G4, G28, G30 or G53 in the block of a start code, or of a mirror cancel, because both take the words of the block;
- on FANUC, polar coordinates together with AI contour control (`G5.1 Q1`, `G8 P1`);
- a centre of the transform more than 1 km from zero, and an arc whose own centre is that far away, as it is programmed or where the transform puts it;
- a first move after a start or an end that is incremental on any axis (Z too), that is an arc in any plane, or (after `G68`) that has only one of X and Y. A cycle with a repeat count of 0 does not count as that move. Nor does `G91 G28 Z0.` when the transform did not touch Z (a rotation, a mirror). After a scaling of Z that block is an error, and so is `G91 G28 X0. Y0.` after a rotation: the control may go on from another value, so give the axis in a G90 move first. After the others, an axis that the first move leaves out is taken to stay where it is, with a warning;
- an arc under uneven scaling, an arc with I, J or K in polar coordinates (also with R), and a cycle with Z scaled on a control other than Haas;
- a Haas mirror about a point that is not zero, because the manual describes it in two ways.

FANUC scales only the axes that a parameter names: gcode-sim scales X, Y and Z, with a warning.

## Limits

3 axes with a vertical tool only (no undercut, T-slot or side cutter); cutter compensation, G10, G52, G92, the uses of G68, G51, G51.1, G101 and G16 that the section above does not name, subprograms, macro statements, probing moves and any other G code that gcode-sim does not interpret are not applied, and each is an error where it appears, so the run cannot pass; on FANUC and Haas a length without a decimal point is an error, because the control may read `Z-5` as 0.005 mm; a G28, G30 or G53 move of X or Y with Z below the stock top is an error; all work offsets are taken as one zero; the tool holder and shank are not checked. A STEP model read with `--features step` is meshed to within a tenth of `--tol` of its curved faces, so a round wall reads right at the tolerance; the number of mesh steps each way is limited on a freeform, cone, sphere or torus face, so a very large one can be further off. An STL model is compared as it is: export it with a chord error well below `--tol`, because coarse facets show as a false deviation on round walls and can hide a real one.
