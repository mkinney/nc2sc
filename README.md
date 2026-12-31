# nc2sc: G-code to SolidCraft

See what a CNC program cuts before any metal is cut. `gcode-sim` reads a posted 3-axis milling program for a named control, removes material from a stock block with the program's tools, and writes the machined part as STL and 3MF, which SolidCraft imports. With a model of the part it measures the deviation: the worst over-cut and the worst material left, the program lines that cause them, pass or fail at a tolerance, and a colour map.

**[Try it in your browser](https://labs.craftydevs.org/nc2sc/)**: drop a program, see the part and the toolpath, save both for SolidCraft. Nothing is uploaded ([more](docs/web-page.md)).

**Download `gcode-sim`** for Windows, macOS or Linux from the [releases](https://github.com/mkinney/nc2sc/releases) (from version 0.1.0 on; each release says how to start it, and [CHANGELOG.md](CHANGELOG.md) what it can do). **Is a program judged wrongly?** [Tell us](#reporting-a-problem), above all when a bad program passes.

## What can I do with my old G-code?

You have programs from prior jobs, and the models are gone. With only the program you can:

- **Get the part back.** Convert the program to a shape, open it in SolidCraft, and read the hole positions, diameters, pocket depths and outline, to draw the part again or to quote it. [lost-model](examples/lost-model/README.md)
- **Find out which program made that bracket.** Turn a folder of programs into one page: a picture, the size, the stock, the tools and the warnings of each. [job-library](examples/job-library/README.md)
- **Check it before you run it again.** Units, rapids into the stock, the stock that it needs, and what is different on another control. [before-you-rerun](examples/before-you-rerun/README.md)
- **Compare two versions of a program.** Run both and compare the parts and the pages. [caught-it](examples/caught-it/README.md)
- **Get the tool list before you load the machine.** Each page has it: shape, size, deepest cut, first line. [Test part 4](examples/part4/out/part4-cut.md#tools-in-the-order-of-use)
- **See where the time goes.** Cutting, air cutting, rapids, tool changes and dwells for each tool and operation, and the ten longest stretches with their lines: `--time`, or the web page. [How](docs/usage.md#cycle-time)
- **See how much metal comes off, for a quote.** Each page has the stock, the chips and the part in cm3. [Test part 4](examples/part4/out/part4-cut.md)

## Gallery

| | |
|---|---|
| [<img src="examples/lost-model/out/bracket.png" width="400" alt="A bracket with a pocket, a bore and four holes">](examples/lost-model/README.md) | **[The model is gone, the program is not](examples/lost-model/README.md)**<br>From a program of 130 lines to a part with sizes, step by step. |
| [<img src="examples/job-library/out/hole-work.png" width="400" alt="A plate with seven holes">](examples/job-library/out/index.md) | **[Which program made that bracket?](examples/job-library/README.md)**<br>Seven programs, one command, [one page](examples/job-library/out/index.md). |
| [<img src="examples/before-you-rerun/out/cover.png" width="400" alt="A cover with three grooves that the rapids cut">](examples/before-you-rerun/README.md) | **[Before you run an old program again](examples/before-you-rerun/README.md)**<br>Thicker stock and another control: the rapids cut three grooves, and `Z2` is not 2 inches on every machine. |
| [<img src="examples/compare-with-model/out/first-part.deviation.png" width="400" alt="A green plate with four blue corners">](examples/compare-with-model/README.md) | **[Does the program cut the model?](examples/compare-with-model/README.md)**<br>A posted program against its model: four slivers are left on the corners. |
| [<img src="examples/caught-it/out/before.png" width="400" alt="A plate with an island">](examples/caught-it/README.md) | **[A pass that cuts nothing](examples/caught-it/README.md)**<br>The part is right, and 208 mm of the program cut air. |
| [<img src="examples/planted-mistakes/out-inch/planted.png" width="400" alt="Two slots joined by a gouge">](examples/planted-mistakes/README.md) | **[Three planted mistakes](examples/planted-mistakes/README.md)**<br>No G20, a rapid through the stock, the length of the wrong tool. |
| [<img src="examples/two-controls/out/arc.png" width="400" alt="A plate with a hook-shaped slot">](examples/two-controls/README.md) | **[One arc, two controls](examples/two-controls/README.md)**<br>LinuxCNC refuses it. On a FANUC it depends on a parameter. |

### Coming: old program to editable design

*From an old G-code file to a design you can change, in minutes.* The first step is here: `--rebuild` makes an editable model of a 2.5D part ([how](docs/usage.md#rebuild-an-editable-model)). The rest needs [#30](https://github.com/mkinney/nc2sc/issues/30). [Make Parametric](https://github.com/mkinney/solidcraft-make-parametric), a SolidCraft plugin that turns the numbers of a design into named parameters, is released. The plan: take only the program, get a SolidCraft model with real holes and pockets, give its sizes names (`hole_dia`, `pocket_depth`, `plate_length`), change one, and make a new program from it in CamCraft.

## What is here now

Level 1: simulate, mesh, compare. Level 2, on the command line: `--rebuild` writes a 2.5D part as a SolidCraft command script with floors, walls, bores, drilled holes and patterns of holes that can be edited ([docs/usage.md](docs/usage.md#rebuild-an-editable-model)).

nc2sc started as the crate `crates/gcode-sim` of [CamCraftLabs](https://github.com/mkinney/CamCraftLabs) (CamCraftLabs#668) and moved here with its history. Issue numbers in the first three commits, `#668`, are CamCraftLabs issue numbers. It is built to [CamCraft](https://github.com/NeoTech/Camcraft)'s rules so that it can fold into CamCraft later; the fold-in plan is in [docs/decisions/668-gcode-sim.md](docs/decisions/668-gcode-sim.md).

## Built clean room

Written from public G-code standards (RS-274; ISO 6983 is also an allowed source) and from control manuals read for behaviour only; control facts are in our own words, with the manual and page.
No Autodesk (Fusion, HSMWorks, Inventor CAM) code, post files or G-code output was read or used, and there is no probing-macro code.
No GPL or LGPL code is included or linked (such tools may only run outside, in tests). Licence: Apache-2.0.
The full statement: [docs/CLEAN-ROOM.md](docs/CLEAN-ROOM.md).

## Build and run

Rust 1.95 or newer.

```sh
cargo build --release
cargo test

./target/release/gcode-sim part.nc --control tormach --stock 101.6,76.2,19.05 \
    --model part.stl --tol 0.05 --res 0.1 --facts data/ncfacts --out sim/ --format brief

# a STEP model needs the optional STEP reader:
cargo build --release --features step
./target/release/gcode-sim part.nc --control haas --stock model,2,0.5 --model part.step
```

Plasma, laser (Grbl) and waterjet cutting programs: `sheet-sim` gives the cut parts and the skeleton as a SolidCraft design, and checks the cuts ([docs/sheet.md](docs/sheet.md)). It also reads wire EDM programs with an upright wire: the start holes, the offset, and what drops before its last pass ([docs/wire.md](docs/wire.md)).

On Windows: install Git, and Rust with [rustup](https://rustup.rs) (the MSVC toolchain, with the C++ build tools that it asks for). Then use the same `cargo` commands; the program is `.\target\release\gcode-sim.exe`. Put a path with a space in quotes. In PowerShell, write each command on one line, without the `\` at the line ends. If you cloned before `.gitattributes` was there and the build says `carriage return`, clone again.

All options, the exit status and how the deviation is measured: [docs/usage.md](docs/usage.md).

`--facts data/ncfacts` points at the control facts copied from CamCraftLabs ([data/ncfacts/README.md](data/ncfacts/README.md)); with it, a G or M code that the control's facts do not name is reported.

The crates `nc-lint` (its G-code tokenizer), `ncfacts` (the facts loader) and, for `--features step` only, `machinability-web` (STEP reader and mesher) come from CamCraftLabs as git dependencies pinned to one commit ([docs/decisions/668-nc2sc-move.md](docs/decisions/668-nc2sc-move.md)).

## What the converter does not do (not bugs)

These are known limits of this version.

- **3-axis milling with a vertical tool, and a bar that an A axis turns between the cuts** ([how](docs/usage.md#a-bar-in-an-a-axis-indexed), command line only). No cut while A turns, no other 4th or 5th axis, no lathe or turning, no mill-turn. Plasma, laser, waterjet and [2-axis wire EDM](docs/wire.md) programs have their own tool, [`sheet-sim`](docs/sheet.md); wire EDM with taper is an error. A B, C, U, V or W word is an error, and so are G43.4 and an A word without `--bar` or in a feed move.
- **An editable model only of a 2.5D part, and only on the command line.** It follows 3D tool paths, and the result is a mesh (STL, 3MF) with no features or sketches. `--rebuild` adds a model with features for flat floors, walls, bores and drilled holes; ball-nose surfaces, chamfers along an edge, bull-nose corner radii and ramps are listed as not rebuilt, and the run fails. The web page does not rebuild.
- **The web page and the [SolidCraft plugin](plugin/README.md) have lower limits** than the command line and do not compare with a model. The plugin's releases are in [mkinney/solidcraft-nc2sc](https://github.com/mkinney/solidcraft-nc2sc/releases).
- **Controls:** LinuxCNC, Tormach PathPilot, FANUC, Centroid CNC12, Haas, Grbl 1.1, grblHAL, Mach3, Mach4, Mazak (EIA/ISO programs only, not MAZATROL; [what is read](docs/usage.md#mazak-eiaiso)), Okuma OSP (machining centers, with no fixed cycles yet: [what it reads](docs/usage.md#okuma-osp)) and Siemens SINUMERIK 828D, chosen with `--control`. For SINUMERIK only a first part of the language is read (straight moves, arcs, units, G90/G91 with `AC()` and `IC()`, work offsets, T numbers and M6): frames (TRANS, ROT), cycles, subprograms, variables and tool names are errors ([the list](docs/usage.md#sinumerik)). There is no setting for any other control (for example HEIDENHAIN); its program may give errors or be read wrongly.
- **No undercuts.** The stock keeps one material height for each grid cell (Z-dexels), so a cut under a ledge also removes the ledge in the result.
- **Tool shapes:** flat, ball, bull-nose, drill and chamfer (with a sharp or a flat tip), and taps and thread mills, which are checked but cut nothing (see Threads below). T-slot, dovetail, lollipop and back-chamfer mills cannot be described. A tool comes from the `--tools` table or from a CamCraft tool comment; without one, its moves are not simulated (an error). Moves before the first tool change (M6) are not simulated either, except on Grbl, which has no tool change: its first T names the one tool (tool 0 without a T).
- **Drill angles are assumed only when asked, and only for a plain drill.** A drill comment with a diameter and no point angle is an error on the command line, unless `--drill-angle` or `--spot-angle` is given. The web page assumes 118 and 90 degrees in two fields that can be changed or emptied. An angle is assumed only for a comment that matches the short grammar of a plain drill in full ([the grammar](docs/usage.md)), never for a tool that taps, and only when every comment of that tool says the same drill. One warning lists every tool with an assumed angle ([#54](https://github.com/mkinney/nc2sc/issues/54)).
- **A tap that only a comment names needs its thread there**, in full and in agreement with its diameter, as in `(T8 M6x1 tap - TAP D6)` ([the grammar](docs/usage.md#threads)). Any other tap, and every thread mill that only a comment names, has no shape: its moves are not simulated, and that is an error. Name it in `--tools`.
- **Cutter compensation (G41/G42): in the XY plane (G17) only** ([#1](https://github.com/mkinney/nc2sc/issues/1)). The tool centre runs beside the programmed lines and arcs, at the radius of tool `D` of the `--tools` table (half its diameter, or its `comp=` or `wear=` value). It goes around an outside corner on an arc and turns at an inside corner where the two offset paths cross. The first move after G41/G42 is the lead-in and the first move after G40 is the lead-out; both must be straight moves in X or Y. Every other case is an error (`cutter-comp`); the path is then simulated as programmed, so the run cannot pass:
  - a rotation, mirror, polar coordinates or scaling in force, or one that starts while compensation is on or before the move after G40;
  - G18 or G19; G41/G42 or another `D` while compensation is on; two of G40, G41 and G42 in one block (they are one modal group); an arc as lead-in or lead-out;
  - a `D` that is not in the `--tools` table (a tool known only from its comment is not enough); `D0`, except on Haas and FANUC, where it is no offset; no `D`, except on LinuxCNC and PathPilot, where it is the loaded tool (tool 0 is an error);
  - an inside arc that is not larger than the radius, an inside corner with no room for it, or a path that turns back on itself;
  - while it is on (the lead-in included): a move in Z only, a canned cycle (also a block that only selects one), a work offset (G54 to G59.3, also the one in force), G28, G30, G53, a tool change (on LinuxCNC and PathPilot also M61), or I, J or K on a straight move; also I, J or K with G40 or on the move after it;
  - an offset arc that needs more than 100,000 chords; with `--travel`, a move after the lead-in from a position of another work offset or tool;
  - on LinuxCNC and PathPilot: a lead-in shorter than the radius (on PathPilot also one equal to it, or a G0), a lead-out shorter than the tool diameter, or two G0 moves in a row while it is on;
  - on Haas: a lead-in or a lead-out with G0 (use G1), a lead-in or a lead-out that is not longer than the radius, M0, M1, M2, M30 or G103 while it is on;
  - on FANUC: a G41, G42 or G40 block with no move in X or Y (a G40 while no offset is on needs none), or M2 or M30 while it is on;
  - on Grbl and grblHAL: always. Grbl has no G41 or G42 (`not-on-control`, and the block is not run), and on grblHAL they need a plugin;
  - on Mach3 and Mach4: always. They can take the offset from a P word, and their rules are not simulated;
  - on Mazak, Okuma and SINUMERIK: always. The rules of these controls are not followed yet.

  The offset value in the control itself is not known: the simulation takes the tool table. A wall on the far side of the tool (a slot narrower than the tool) is not checked. On FANUC, too many blocks with no move between two compensated moves can make the control cut too deep; how many depends on a parameter of the machine, so that is not checked either.
- **Not simulated, each an error:** macro conditions, loops (IF, WHILE, GOTO) and functions (SIN, SQRT) on controls other than FANUC and Haas, system variables, and on the controls not named in the next line every variable (`#`), calls to a program in another file (M198, or M98 to a program that is not in the file), a jump with M99 P, O-word conditions and loops, probing, G10, G52 and G92 offsets, and any other G code that the converter does not interpret (for example the Haas pocket and bolt-hole cycles).
- **Macro variables:** `#1=[#2+1.]` and `X#1` with `+ - * /` and brackets are run on LinuxCNC, PathPilot, FANUC, Haas and Centroid. A variable with no value is an error ([what is read](docs/usage.md#macro-variables)). On FANUC, Haas and Centroid `G65 P9100 X1.5` runs a macro of the same program ([the rules](docs/usage.md#macro-calls-with-g65)); on the other controls G65 is an error. On FANUC and Haas IF, WHILE and GOTO are followed ([the rules](docs/usage.md#if-while-and-goto)), and functions such as SIN and SQRT are worked out ([which ones](docs/usage.md#functions)).
- **Subprograms:** run when they are in the same program: M98 and M99, the Haas M97, and `sub`, `call` and `return` O-words on LinuxCNC and PathPilot, with the repeat count and the nesting limit of the control ([the rules](docs/usage.md#subprograms)). On Haas an M98 gives a warning, because the control runs a program of its own. On Grbl, grblHAL, Mach3, Mach4, Mazak, Okuma and SINUMERIK each call is an error. So is a call or a return while cutter compensation is on, and, on the other five controls, program text after the closing `%`. On every control, program text after M2 or M30 (on SINUMERIK also M17) is an error.
- **Blocks with `/`** are run, with a warning: the block delete switch of the control is taken as off ([more](docs/usage.md#blocks-with-a-slash)).
- **Rotation, mirror, polar coordinates and scaling: one at a time, in the XY plane.** FANUC: G68, G51.1, G16 and G51 P. Haas: G68, G101 about work zero and G51 P. Centroid: G68 with X, Y and R, and G51. Two together, and every other form or control, are errors ([the list](docs/usage.md#rotation-mirror-polar-coordinates-and-scaling)).
- **Canned cycles:** G73, G74, G76 and G81 to G89, in the XY plane (G17) only; on grblHAL only G73, G81, G82, G83, G85, G86 and G89, on Grbl and Okuma none, on LinuxCNC not G76, G87 or G88, on PathPilot not G74, G76 or G87, on Centroid not G86, G87 or G88, on Mach3 not G74, and on Mach3 and Mach4 not G76 or G87, and none in G91 (each other one is an error). Each hole is cut as one straight feed to the bottom, with the diameter of the tool: no pecks, dwells, fine-boring shift (G76) or back boring (G87). A cycle that starts below R goes up to R first only on the controls whose manual says so ([more](docs/usage.md#rapids-and-machine-positions)).
- **Threads** are not drawn. A `tap` or a `threadmill` of the tools list, or a tap that its comment gives in full, is checked against the hole under it and against the pitch in the program, and the report lists each thread (position, depth, pitch). LinuxCNC and PathPilot G33.1 is read as a tapping move.
- **Work offsets:** G54 to G59 and the others are all taken as one zero for the cut. The travel check keeps them apart.
- **Start position:** at the start, and after a tool change, G28, G30 or G53, the tool is taken to be above the stock. A move of X or Y to a machine position with Z below the stock top is an error. So is a feed move in X or Y before the program gives a Z, and a G53 to a machine Z other than zero is a warning.
- **Rapids in two or three axes:** on Haas and FANUC a setting decides if they are straight. gcode-sim looks at the straight line and at the path with the same rate on each axis (45 degrees first). Your machine can have other rates, so a third path is possible that is not checked ([more](docs/usage.md#rapids-and-machine-positions)).
- **M codes:** only those that a manual page names as harmless are passed over. Any other one is an error, because it may move the tool or jump: also the M codes that the builder of your machine added ([more](docs/usage.md#m-codes)).
- **G90 and G17:** a program that does not give them is run with them, with a warning.
- **Units:** if a program moves before G20 or G21, the converter takes the unit from `--units` (a note). Without `--units` it takes mm and reports an error.
- **Decimal points:** for FANUC, Haas and Mazak, a length without a decimal point (`Z-5`) is an error, because the control may read it in the smallest unit.
- **Range:** a move or an arc that goes more than 1 km (1,000,000 mm) from zero is an error, and nothing of it is simulated.
- **Resolution:** walls are placed to within half a grid cell (`--res`, 0.1 mm unless you change it), and smaller features may be lost.
- **File sizes:** a program over 64 MiB, a program line over 64 KiB, a tool table over 1 MiB and a model file over 256 MiB are refused.
- **Line ends:** LF, CR LF as on Windows, or LF CR CR. A program or a tool table with a carriage return in the middle of a line (also one with the CR line ends of old Macs) is refused.
- **Size:** a program of more than 4,000,000 moves is an error and is not simulated from there. An arc is many moves.
- **Work:** a cut that would take hours (very many moves of a wide tool on a fine grid) ends with the error `too-much-work`, and so does the reading after 1,000,000 errors (`too-many-findings`). The run fails and says at which line it ended. A coarser `--res` takes much less work. The longest program of this repository takes less than 1/1000 of the limit ([the numbers](docs/decisions/174-outputs-and-limits.md)).
- **Models:** a STEP model (builds with `--features step`) is meshed to within a tenth of `--tol`, but a very large freeform, cone, sphere or torus face can be further off (the number of mesh steps each way is limited). An STL model is compared as it is: export it with a chord error well below `--tol`, or its facets show as a false deviation on round walls and can hide a real one. A model with a corner more than 1 km (1,000,000 mm) from zero, or with more than 2,000,000 triangles, is refused.
- **Comparison:** the stock bottom, and the sides below the cut, are not compared with the model.
- **Holder, shank and fixtures: only what you describe.** The shank, the flute length and the holder are checked against the stock for a tool whose `--tools` line gives them, and vise jaws and clamps are checked as the boxes given with `--fixture` ([usage](docs/usage.md)). The web page takes the holder in its tool list and has no field for fixtures.
- **Machine travel is checked only when you give it** (`--travel`, command line only). With the travel alone, the program's extent is compared with it. With the machine position of each work offset too (`--work-offset`, `--tool-length`), each move is checked. No machine is built in. Rotary axes, the tool changer and what is on the table are not part of the check. On SINUMERIK there is no travel check yet: `--travel` is an error.
- **The cycle time is an estimate** ([how](docs/usage.md#cycle-time)): rapids and tool changes take the times that you give, or assumed ones that are named. Acceleration, the pecks of a drilling cycle, and moves to a machine position have no time.
- **Not checked:** the spindle head, and feeds and speeds.

**A pass is not a safety certificate.** Check every program with the control's own graphics and an air cut before you cut a part.

## Reporting a problem

Read [docs/REPORTING.md](docs/REPORTING.md) first: this project is built clean room, and some G-code must never be attached. Then use the [G-code converter problem form](https://github.com/mkinney/nc2sc/issues/new?template=nc2sc-problem.yml).

## Contributing

[AGENTS.md](AGENTS.md) has the rules for every contributor, human or agent; [CONTRIBUTING.md](CONTRIBUTING.md) has the short form.

## Licence

Apache-2.0 ([LICENSE](LICENSE)), the same as CamCraftLabs and CamCraft.

nc2sc is an independent project. It is not made, reviewed or endorsed by Tangency Labs (the makers of SolidCraft), Autodesk or any maker of a control.
