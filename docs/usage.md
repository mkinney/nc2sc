# gcode-sim usage

[README](../README.md) · from CamCraftLabs `docs/tools/gcode-sim.md`

Reads a posted 3-axis milling program for a named control, removes material from a stock block with the program's tools, and shows what the program actually cuts before any metal is cut. It reports rapids that cut stock, cuts with the spindle stopped and steep feed plunges. Of more than 50 plunges the report lists the deepest, and the brief output has one line for each tool, with the count and the deepest one. It writes the machined part as STL and 3MF. With a model it gives the deviation: the worst over-cut and the worst material left, the program lines that cause them, pass or fail at a tolerance, and a colour map (PLY and 3MF, a colour on each vertex). Level 1 of CamCraftLabs#668; the decisions are in [docs/decisions/668-gcode-sim.md](decisions/668-gcode-sim.md). To report a problem, read [REPORTING.md](REPORTING.md) first.

```sh
cargo run --release -- part.nc --control tormach --stock 101.6,76.2,19.05 \
    --model part.stl --tol 0.05 --res 0.1 --facts data/ncfacts --out sim/ --format brief
# a STEP model needs the optional STEP reader:
cargo run --release --features step -- part.nc --control haas --stock model,2,0.5 --model part.step
```

- `--control`: `linuxcnc`, `tormach`, `fanuc`, `centroid`, `haas`, `grbl` (Grbl v1.1), `grblhal`, `mach3`, `mach4`, `mazak` (see [Mazak EIA/ISO](#mazak-eiaiso)) `okuma` (see [Okuma OSP](#okuma-osp)) or `sinumerik` (see [SINUMERIK](#sinumerik)). The control changes what the program cuts in a few places (arc centre modes, the G98 return level, the repeat word of a cycle, the arc radius check); each rule has its manual page in the report.
  - **Grbl** has no canned cycle, no tool change (M6) and no G90.1: a block with a code or a word letter that Grbl does not have is an error (`not-on-control`) and is not run, as at the machine (after an M6 the run goes on, to show the cut). A block that Grbl refuses for another reason (`block-refused`: two codes of one modal group, an arc with no end in its plane, a word that nothing uses, a feed move with no F) is not run either, and changes no mode and no unit. G43.1 moves nothing, and an offset other than zero is an error, on grblHAL too. The first T names the tool in the spindle for the whole program, and a program with no T cuts with tool 0 (`0 flat 6` in `--tools`); a second, different T is an error (`tool-change`).
  - **grblHAL** runs G73, G81, G82, G83, G85, G86 and G89; the other cycles, L in a cycle and P on an arc are errors. So are a cycle block without its Z, R, Q (G73, G83) or P (G82, G89), G53 without G0 or G1 in its block, and a code that its document does not name or gives only to a lathe or a plugin (`not-on-control`). A block with two codes of one modal group, a word twice, a feed move (G1, G2, G3) with no F, or a code without a word that it needs (G4 with no P) is an error and is not run (`block-refused`). After G80 the control is in G1. The reasons are in [3-grbl-dialects.md](decisions/3-grbl-dialects.md).
  - **Codes in one block, and K0** (the reasons are in [112-codes-in-one-block.md](decisions/112-codes-in-one-block.md)): on FANUC, Haas, Centroid and Mazak, G80 beside G0 to G3 ends only the cycle, in either order; on LinuxCNC, PathPilot, Mach3 and Mach4 write G80 first, in its own block. On LinuxCNC and PathPilot, G80 beside a motion code is an error in either order, and so is G80 beside a cycle code on Haas and Mazak (`no-motion-mode`); on Mach3 and Mach4 a motion code after the G80 is run, with a warning (`g80-not-alone`). A G80 alone with no cycle in force leaves the G0 to G3 of an earlier block in force on FANUC, Haas, Centroid, Mazak and Mach4; after a cycle only Centroid goes back to the G0 to G3 before it. The repeat count of a cycle is K on FANUC (L on its G84.2 and G84.3) and Centroid, and L on the others; the other letter with a value other than 1 is an error on FANUC and Centroid, but for the L of G83 on Centroid, a dwell. G0 to G3 end a cycle with no axis word too, also in the block of the next cycle code, so the next cycle needs its own Z and R. A count of 0 drills nothing: on Haas (L0) the X and Y of the block are a rapid move; on FANUC, Mach3 and Mach4 a later hole that leaves out such an X or Y, or gives it in G91, is an error (`cycle`), also when the number is the same but the work offset is another one: give it again in G90. A block with a count of 0 does not check the levels of its cycle. LinuxCNC and PathPilot do not allow 0, and no fact explains it on Centroid, so there it is an error. The P of G54.1 on FANUC, and of G54 on Centroid, must be the number of a work offset: a whole number from 1 to 300 on FANUC and 12 on Centroid; any other is an error (`work-offset`), and so is G54.1 on Haas and Centroid, whose facts do not name it. On Centroid, G64 has a P of its own: a P from 1 to 12 beside G54 and G64, beside G54 and a G30, G73, G81 or G83, or beside G54 while a cycle that may take a P is in force, is a warning (`work-offset`), or an error when a travel is given. On PathPilot a P other than 1 in a block with G54.1 and an arc is an error (`arc-turns`): it may be the offset or the turns. Haas G174 and G184 are errors, their X, Y and Z are not run as a move, and the position is not known after them.
  - **The codes of a block**, on every control but Grbl, grblHAL, Okuma and SINUMERIK, which have rules of their own: two codes of one modal group are an error (`modal-group`) and none of them is run, also on a control that would run the last one (on Mazak G90 and G91 may share a block; G80 beside a motion code has the rules above). On Haas, Centroid and Mach4, which take one M code in a block, any two (`M3 M8`, `T1 M6 M3`) are an error (`one-m-code`). M19 beside M3 or M4 is an error there and on LinuxCNC and PathPilot, and a warning (`spindle-unsure`) on FANUC, Mach3 and Mazak. A code with more than one decimal (`G1.04`) is an error and is not rounded (`code-not-interpreted`), and so is a cycle code that the control's facts do not give (`G81.1`). On FANUC and Mach4, G84.2 and G84.3 are read as rigid tapping cycles (on FANUC, the Series 15 format): each is one hole to Z. A line with only text (`123`) is an error (`word-format`); text after a `%` is an error on LinuxCNC and Haas and a warning on the others. On Centroid a line with `:` in its first column is a comment. A hole with a Z or R kept from the other of G90 and G91 is an error (`cycle`): give both again. On Haas a row of holes in G91 with only X, Y and L after a G90 cycle is drilled at the levels of that cycle. The reasons are in [100-block-codes.md](decisions/100-block-codes.md).
  - **Mach3 and Mach4**: an arc with I, J or K before any G90.1 or G91.1 is an error (`arc-centre-mode`), because a setting of the control decides how it is read: state the mode in the program. A cycle before any G98 or G99 is run as G98, with a warning. A cycle code in a block with no X, Y, Z or R (`G81` alone, `G4 P1 G81`) is an error (`cycle-no-axis`). A cycle in G91 is an error, and on Mach4 so is another tool beside M6 than the one selected before it (`tool-change`). G41 and G42 are always an error (`cutter-comp`). On Mach3, G70 and G71 are inch and millimetre, and `//` starts a comment. The reasons are in [4-mach-dialects.md](decisions/4-mach-dialects.md).
- `--stock`: a size `X,Y,Z` in mm (centred on X0 Y0, top at Z0), a box `xmin,ymin,zmin,xmax,ymax,zmax`, or `model,XY,TOP` (the model's box grown by the margins).
  - **Canned cycle blocks** on LinuxCNC, PathPilot, FANUC, Centroid and Haas: a block with no X, Y or Z that names a cycle or gives it an R (`cycle-no-axis`) drills at the present XY on FANUC when it has an R, and is an error on the others. G28, G30 or G53 while a cycle is in force is an error or a warning (`machine-move`): write `G80` first. G0 to G3 end the cycle, also with no axis word, so the next cycle needs its own Z and R; on FANUC, G0 to G3 in the block of a cycle code is an error (`modal-group`). On every control but Okuma and SINUMERIK, which have their own readers, a word given twice in a block (G and M aside) is an error (`word-twice`, on Grbl and grblHAL `block-refused`). The reasons are in [98-cycle-blocks.md](decisions/98-cycle-blocks.md).
  - **One P for two codes, and numbers that are not whole** (the reasons are in [104-shared-p-and-numbers.md](decisions/104-shared-p-and-numbers.md)): a P that two codes of a block can take is an error when one of them is a work offset (`work-offset`) or the turns of an arc (`arc-turns`, but for P1). When it is only a time, an output or a tolerance, as in `G4 G82 ... P1`, it is a warning (`shared-word`), as is `G54.1 P2 G64` on PathPilot. Write the two codes in two blocks. An H beside G43 or G44 (`length-offset`), a P beside G30 (`machine-move`) and the turns of an arc (`arc-turns`) that are not whole numbers are errors. On FANUC and Mach4, G30 has P2 to P4 only.
- `--tools`: one line a tool, `<T> <flat|ball|bull|drill|chamfer|tap|threadmill> <diameter> [r=<corner>] [angle=<deg>] [tip=<diameter>] [pitch=<pitch>|tpi=<threads per inch>] [f=feed|pitch] [comp=<diameter>] [wear=<radius>]` and the fields of the shank and holder below, and `units mm` or `units inch` lines. `tip=` is the flat at the point of a `chamfer` tool; without it the point is sharp ([#208](https://github.com/mkinney/nc2sc/issues/208)). `comp=` and `wear=` are for cutter compensation only: G41/G42 with `D<T>` offset by half the diameter, by half of `comp=` (the diameter in the control's D register), or by half the diameter plus `wear=` (which may be negative); give one of them at most. The cut itself always has the tool's diameter. A tool that is not in the table is read from CamCraft's tool comment, for example `(T31 ... - BULL-NOSE D0.25 R0.003)`; a drill or chamfer comment gives its angle only as `<N>deg` in the name. A tap comment gives a tap only when it has the thread in full, and a thread mill that only a comment names has no shape: its moves are not simulated, an error; give it in the table (see Threads). A tool with no shape (no table entry and no usable comment) is an error that names it (`tool-unknown`), once per tool, when it moves, and also when it is only in a canned cycle or a tapping code that moves nothing, such as a `G84` with no axis word or a block with only R; a cycle with no tool loaded is the same error as the moves before the first tool change ([#63](https://github.com/mkinney/nc2sc/issues/63)).
- **Shank and holder** ([#17](https://github.com/mkinney/nc2sc/issues/17)): four more fields of a `--tools` line, in the unit of the line, measured from the tip: `flute=<cutting length>`, `shank=<diameter>` (the cutter's when it is not given), `stickout=<tip to the lower face of the holder>` and `holder=<diameter>x<length>[,<diameter>x<length>...]`, the holder's cylinders from its lower face up. Example: `T1 flat 6 flute=12 stickout=25 holder=30x20,50x40`.
  - `shank-into-stock` (error): material stands higher than the flutes where the tool goes. A shank that is thinner than the cutter does not help, because the flutes do not cut that material.
  - `holder-into-stock` (error): the holder goes into the stock that is left at that moment, or material stands higher than its lower face where the cutter goes.
  - One finding for each program line, tool and part, with the deepest point; the way out of a hit is a finding too. The counts are in the report's `run` (`shank_into_stock`, `holder_into_stock`, `fixture_hits`). A side contact of up to 0.01 mm is touching, not a hit.
  - `shank=` needs `flute=`, and `stickout=` and `holder=` go together; anything else is refused, because it would check nothing. When any of this or a fixture is given, a note names each used tool whose holder or flute length was not checked. A tool described only by a program comment has neither: give it in `--tools`.
- `--fixture xmin,ymin,zmin,xmax,ymax,zmax` (mm, work coordinates, repeatable): a box, such as a vise jaw or a clamp, that no part of a tool may go into, at feed or rapid: `fixture-hit` (error). The tool has no upper end, so a move under a bridge is a hit too. With fixtures, a tool of unknown height is taken to be above them, and a move to a machine position below the highest one is an error. Without `--fixture` no fixture is checked.
- `--drill-angle <deg>`, `--spot-angle <deg>`: the point angle to assume for a plain drill or spot drill whose comment gives no angle (for example 118 and 90; 135 is usual for harder material). Off unless given: such a tool then has no shape, and that is an error. An angle in the comment (`<N>deg` in the name) or in `--tools` always wins. Every tool with an assumed angle is listed in one warning (`assumed-angle`) and in the report's `run.assumed_angles`, which is never cut. The engine refuses an angle that is not above 0 and below 180.
  - **The grammar of a plain drill** (`src/plain_drill.rs`, the one place): an angle is assumed only for a tool comment `(T<n> <name> - DRILL D<size>)`, exactly `DRILL D<size>` after the last ` - ` with nothing after the size, whose name has only these words (any case): the tool number `T<n>`; the size again (`6`, `0.201`, `.25` or `1/4`, with or without `mm`, `in` or `"`, that agrees with D in the program's unit: rounded half away from zero to D's decimals, it is D, and D rounded to its decimals is the size, compared exactly with no tolerance: `1/4` and D0.25, `13/64` and D0.2031, `6mm` and D0.2362 in G20, `3/2` and D2, but not `3/2` and D1, `2999999/2000000` and D2, nor `6in` and D6 in G21; a number too long to compare exactly does not agree); and the words drill, spot, deep, stub, jobber, carbide, hss, cobalt, coated, mm, in and inch (a unit word must be the program's unit). A name with `spot` is a spot drill. Any other word or sign anywhere in the comment (a tap, a thread size, a reamer, a countersink, a centre drill, an angle in any notation, another size, `DRILL-TAP`) assumes nothing: the tool is an error, as without the option.
  - **A tool that taps takes no assumed angle**: a plain drill used in a tapping cycle (G74, G84, and the rigid tapping codes of the control: G33.1 on LinuxCNC, PathPilot and grblHAL, G84.2 and G84.3 on FANUC, Mach4 and Mazak, the tapping mode G63 on Mazak, G174, G184, G155 and G164 on Haas), with the code on its line or with the cycle still in force from an earlier block, also after a tool change, is an error that names the tool (`assumed-angle-tapping`).
  - Several comments of one tool: the tool takes its shape from its comments only when every one says the same tool (kind, diameter and angle, each rounded once to 0.000001), and an angle is assumed only when they all are the same plain drill. **Closed by default:** every other comment that holds the tool's number anywhere (a `T` not after a letter, or `TOOL`, `TOOL NO` or `TOOL NUMBER`, in any case, then any characters that are not letters or digits, then the number: `( T8 tap)`, `(T/8 tap)`, `(TOOL8 ...)`, `(T8M6 ...)`, `(Tool No. 8)`, `(M6 tap T8)`, `(OPERATION: M6x1-6H T8)`) must be on the allow list (`src/plain_drill.rs`), else it counts as one that cannot be read and nothing is assumed. This holds for every kind of comment: in brackets, an unclosed `(` to the end of the line, and `;` to the end of the line; the list has bracketed forms only, so `; T8 M6 tap` blocks the assumption as `(T8 M6 tap)` does. The list has one form besides the tool comment: an operation header `(OPERATION: <digits> <name> - DRILL - <offset>)` whose name has only `T<n>` and the words above, such as `(OPERATION: 13 Spot T8 - DRILL - G54)`. The offset is a work offset: `G54` to `G59`, `G59.1` to `G59.3`, `G54.1 P1` to `P500`, `G154 P1` to `P99` or `G54 P1` to `P12`. Any other word, size, tolerance or thread (`tap`, `M6x1-6H`, `1/4-20`, `118`) assumes nothing. Comments that differ, or one that cannot be read beside one that can, give the tool no shape, an error (`tool-comments-disagree`) that says which of the two it is and quotes them (at most 80 characters of each; at most 19 tools one by one, then one line for the rest), until `--tools` names the tool. A tool that taps and has a plain drill comment (by this grammar, or by main's before #62, which compared sizes in floating point, so `(T8 3/2 drill - DRILL D1)` counts) is also `assumed-angle-tapping`, whatever its other comments say; both are reported when the tool moves or is in a cycle.
- `--model`: STL (binary or text), or STEP with `--features step`. `--model-units` and `--model-offset X,Y,Z` place it in the program's work coordinates.
- `--facts`: the ncfacts folder; a G or M code that the control's facts do not name is reported.
- `--other-setup xmin,ymin,xmax,ymax` (mm, repeatable): another setup removes the uncut stock in this rectangle. See below.
- `--travel`, `--work-offset`, `--tool-length`: check the program against the travel of the machine. See [Machine travel](#machine-travel).
- `--time`, `--rapid`, `--tool-change`: where the program spends its time. See [Cycle time](#cycle-time).
- `--format json` (the usual) or `--format brief`: what is printed. A control character of the program or of a file name is printed as text (`\x1b`).
- `--probe X,Y`: prints the top of that column and the program line that last cut it.
- `--lang <tag>`: the language of the texts, for example `en`. Without it, the language of `LC_ALL`, `LC_MESSAGES` or `LANG`. English is the only catalog so far, and a language that has none is English. The keys, rule ids and coded values of the JSON report are the same in every language ([33-language-catalogs.md](decisions/33-language-catalogs.md)).
- `gcode-sim --version`, alone: prints the version, for a problem report.

**Files.** `--out` gets `<name>.part.stl`, `<name>.part.3mf` and `<name>.report.json`, with a model also `<name>.deviation.ply` and `<name>.deviation.3mf`, and with `--rebuild` also `<name>.solidcraft.json`. Those of an earlier run are removed before the program is read, so a run that fails leaves no report of another one. An output never replaces the program, the tool table or the model: such a run is refused. Give one program at a time (on a bar, [`--before`](#several-programs-on-one-bar) names the ones that ran before it), and programs of one name (`a/part.nc` and `b/part.nc`) each an `--out` of its own: a later run replaces the files of that name.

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
- *Patterns of holes*: equal holes of one tool (the same diameter, point angle and depth) are one hole and a SolidCraft pattern of it, so one edit changes them all, and the count and the pitch can be changed. A `Row` is three holes or more at one pitch, in any direction; a `Grid` is two or more each way, at right angles; a `Circle` is a full bolt circle of three holes or more at equal angles. Four holes in a square along X and Y are a grid; turned, they are a bolt circle. A pattern puts a copy only where the program drills, at most 0.005 mm off (less with a `--tol` under 0.0125). Part of a bolt circle, a grid with a hole missing and two holes alone stay single holes, and so do more than 2,000 equal holes.

Each name has the program lines that cut the feature. Curves that differ by less than 0.4 of `--tol` become one, so the rounding of a program does not make extra corners.

The features are then compared with the simulation, column by column, with each copied hole where its pattern puts it. A column may differ by the width of one cell at a wall and by `--tol` in Z. What does not fit in these features is listed with its tool and lines ("not rebuilt"), in the output, in the report (`rebuild`) and in the script's note; the verdict is then FAIL and the exit status 1. Ball-nose surfaces, chamfers along an edge, the corner radius of a bull-nose tool and ramps that stay in the part are in this group. So is a floor smaller than four cells: it gets no feature, but its columns still count, so the run fails, unless it is within one cell of a deeper feature; use a finer `--res` to rebuild it. When the stock is less than one full cell wide in X or Y, it cannot be compared: the run stops with an error (exit status 2) that asks for a finer `--res`. When the cell does not divide the stock, the last, partial cell at its +X or +Y side is not compared; a cut there that the model does not have is a warning ("not compared") with its lines, and the verdict does not change: use a finer `--res` that divides the stock (the check is as coarse as its cell). A program with so many floor levels on so fine a grid that the search would take more than some minutes stops with an error (exit status 2) that asks for a coarser `--res`; one whose tool paths need too much memory at one level stops too, and the error says to run it without `--rebuild` or to split it. A program with errors is rebuilt too, with a warning in the script's note.

A CI lane runs the scripts of four programs in SolidCraft and compares the STEP files with the programs (`tools/gcode-rebuild/check.sh`). The decisions are in [docs/decisions/75-rebuild-port.md](decisions/75-rebuild-port.md) and, for the patterns, [docs/decisions/30-hole-patterns.md](decisions/30-hole-patterns.md).

## Threads

A thread is not drawn: a tap and a thread mill remove nothing, and the hole keeps the size it had. Each is checked instead, and a good one leaves one warning for its tool (`thread-not-shown`). The checks take a 60 degree profile (ISO 68-1, ASME B1.1), whose minor diameter is D - 1.0825 P.

```
units mm
8 tap 6 pitch=1            # M6x1: the major diameter and the pitch
units inch
9 tap 0.25 tpi=20          # 1/4-20
6 threadmill 0.18 tpi=20   # the cutter's own diameter, and the pitch
```

- **A tap from its comment** ([#59](https://github.com/mkinney/nc2sc/issues/59)). A tap that is not in the list is read from a tool comment `(T<n> <name> - TAP D<size>)` with nothing after the size, whose name has the thread once, its tool number, and only the words tap, tapping, rigid, spiral, point, flute, plug, bottoming, carbide, hss, cobalt and coated (any case). The thread is `M<diameter>x<pitch>` in mm (`M6x1`) or `<diameter>-<threads per inch>` with a fraction or a decimal in inch (`1/4-20`), and its diameter must agree with D, as a drill's size does, and within 1%. Anything else (`M6` with no pitch, `10-32`, `UNF`, `6H`, `LH`, a form or pipe tap, `M3x0.5` with D6) gives no tap: the tool is an error (`tool-unknown`), so give it in the list. Any other comment that holds the tool's number must be the same tap, or an operation header `(OPERATION: <digits> <name> - DRILL - <offset>)` (or `- TAP -`) with the same words and, if any, the same thread; else it is `tool-comments-disagree`. The tap is then checked as one of the list.
- **Which holes.** Each hole of G74 and G84 (on FANUC also G84.2 and G84.3), and each G33.1 of LinuxCNC and PathPilot straight down (a feed to Z at the pitch K, then back to its start). G33.1 without K, with X or Y, or upward is an error (`rigid-tap`), as is a block with axis words and no motion code after it, and another motion code, G80, G28, G30 or G53 in the block of G33.1.
- **The hole** (`thread-hole`): the hole under a tap must be there, at least the minor diameter wide down to the tap's bottom. The whole thread, out to its major diameter, must be inside the stock, also for a thread mill. A drill's cone does not count, so drill deeper than you tap. A hole so large that the tap meets no metal is `thread-no-metal`. A thread mill must meet no metal inside its thread's depth. The hole is seen on the grid, so an error of its size smaller than a cell can be missed, and a grid too coarse for the hole is an error.
- **The pitch** (`thread-pitch`): F over S in feed per minute, F in feed per turn (G95), the lead Q on Centroid, on Mazak F in G95 (in G94 a parameter and H say if F is a feed or the pitch, so that is an error until you say it with the tap in the tools list, see below), K of G33.1, or the rise of a thread mill's helix for each turn. It must be within 1% of the tool's pitch, and a pitch that the program does not give is an error. Each arc of a thread mill about the axis of a thread is checked where it cuts metal, also one of less than a turn or with no rise; an arc of less than a turn may be off by the last decimal of Z (0.001 mm, 0.0001 inch). Each time a thread mill goes into metal it needs at least one full turn of G2 or G3 in the XY plane before it goes out (a rapid, a tool change, a move above the stock, a whole helix that meets no metal, or a straight move or a lead arc from where it leaves the metal, also when it goes into metal again further on). After a full turn in a hole, a move that goes away from the thread's axis again also ends it, since it heads for another wall. So does, before the full turn, a move that comes in from a wall towards the axis of the coming thread and goes out again. A thread at one axis does not stand in for a part of one at another: arcs that cut metal with no full turn about their axis are an error, unless they join a whole thread with no move between, as a lead-in or a lead-out does. Only the turn from where the helix first meets metal to where it last does counts, not turns in air before or after. It must not move straight along Z in metal.
- **F on Mazak in G94.** `f=feed` with a tap (`8 tap 6 pitch=1 f=feed`) says that the machine reads F of G74 and G84 as a feed per minute, `f=pitch` that it reads F as the pitch. Look it up on the machine: a parameter and H decide it. `f=feed` needs a G94 in the program. When the cycles of one tap do not all have the same H (or none), the pitch is an error from there on. The field is for taps only, and only Mazak looks at it.
- **Outside a tapping cycle** a tap must meet no metal (`tap-no-cycle`, or `rapid-into-stock` at rapid). FANUC M29 counts as a turning spindle for the cycle after it. On Haas, G74 and G84 start the spindle themselves.
- **The spindle** (`cut-spindle-off`): a thread needs M3 or M4 (or FANUC M29, or on Haas G74 or G84 itself) and an S above 0 in force. With S0, or with no S, the spindle is taken as stopped; G96 and G97 drop the S before them. A tool change stops it too, so M3, M4 or M29 must come again after M6 (or M3 or M4 in its block). On every control, more strictly than for the cuts of other tools ([below](#spindle-and-dwell)). G33.1 needs a turning spindle with any tool, also where it meets no metal (`rigid-tap`).
- A drill or a mill used in a tapping cycle is cut as its own shape, with a warning (`tapping-tool`).
- **The report** lists every thread in `run.threads` (line, tool, code, X, Y, bottom Z, depth, pitch, major diameter), at most 1000; `run.threads_count` has the full number.
- Not checked: the hand of the thread, the spindle's direction, the tap's lead, the neck of a thread mill, the pitch of a lead-in or lead-out arc about another axis, and whether two passes of one thread start in step.

## Spindle and dwell

Each cut needs a turning spindle: M3 or M4, and an S above 0. Where the facts of the control say that the spindle stands still, the cut is an error (`cut-spindle-off`). Where they do not say it, or a setting decides, it is a warning (`spindle-unsure`), once for each cause. The pages are in the [decision](decisions/106-spindle-stopped.md).

- **After M6** with no new M3 or M4: an error on LinuxCNC, PathPilot and Haas, a warning on the others.
- **After M0 or M1** with no new M3 or M4: an error on Haas, Mach4 and Okuma, no finding on grblHAL (the spindle stays on), a warning on the others.
- **After M60** on LinuxCNC and PathPilot: a warning, as after M0. **After M19:** an error on LinuxCNC, PathPilot, Haas, Okuma and SINUMERIK, a warning on the others that take it. **After M89** on Haas, and **after G76** on Centroid (it ends with M5): an error; the next hole of that G76 is a warning.
- **S0** is an error for a cut. **An S below 0** is reported also when nothing is cut (`speed-below-zero`): an error on LinuxCNC, PathPilot and Haas, a warning on the others; Grbl refuses the block. **No S** in the program so far is an error on Haas and Grbl, and a warning on the others. **S twice** in a block is an error (`word-twice`), and the last one counts for the cuts.
- **After FANUC rigid tapping** (M29, then G74 or G84) the control sets S to 0, so a cut needs a new S. G80, G0 to G3 or another cycle ends it.
- On Haas, a canned cycle after M6, M0, M1, M19 or M89 is a warning, because the control may start the spindle for it. M3 or M4 in the block of a cut comes after the move there, so with the spindle off that cut is an error.
- **G4** (`dwell`) with no time is an error on LinuxCNC, PathPilot, Haas, FANUC, Mach3 and Mach4 (there `word-format`), and right on Centroid. A negative time is an error on LinuxCNC, PathPilot, Haas and Centroid. A time that no fact covers is a warning.

## Feed and tool length

- **No feed** (`feed-unset`): a feed move with no F in the program so far, with F0 or a negative F, or with no new F after G93, G94 or G95 changed the feed mode. An error where a fact says that the control stops (LinuxCNC and PathPilot for G1 to G3, FANUC for no F and F0), a warning on the others. Grbl and grblHAL refuse the block. The size of a feed is not judged.
- **A cut after G49** or after an H0 that cancels (on Okuma after G53 or H0) (`length-cancelled`): an error when Z was given again in G90 with the same tool, because the tool is then lower than shown by its length, else a warning. A program that never takes a length offset gets no message.
- **A cut whose length offset is not sure** (`length-cancelled` too), a warning but for the first case on LinuxCNC:
  - with no G43 since another tool was loaded: the offset can still be that of the tool before it. On LinuxCNC it is, so there it is an error when Z was given again in G90;
  - with a tool that took no offset, in a program that takes one later;
  - after `G43 H0` on PathPilot, Mach4 and grblHAL;
  - after a G43 with no H on FANUC, Haas, Mazak and Mach4, and on Centroid when no H came before it. On Mach3 a G43 with no H cancels the offset;
  - on FANUC after G28, G30 or G53 moved Z, with no G43 or H since, also when another tool was loaded in between.

  Each tool that cuts so gets its own message.
- **An H that is not the tool number** (`T1` with `G43 H2`): a note (`length-offset-number`).

The pages are in the decisions [#114](decisions/114-feed-and-length.md) and [#154](decisions/154-length-offset-unsure.md).

## Rapids and machine positions

- **A canned cycle that starts below its R.** LinuxCNC, PathPilot and Mach3 go up to R first. FANUC and Haas move in X and Y at the height where the tool is, so a tool in a slot goes through the wall: `rapid-into-stock`. On Centroid, Mach4 and grblHAL no page gives the order: the lower path is run, with a warning (`cycle`). On Mazak it is an error.
- **A rapid in two or three axes** (`rapid-dogleg`). When each axis runs at its own rate, the tool goes at 45 degrees first and then along one axis. gcode-sim looks at that path too, when the straight line is clear, and reports it only when it meets the stock, a fixture, or the shank or holder that you described. On Haas (Setting 335) and FANUC (parameter 1401) a setting decides: an error. On LinuxCNC, PathPilot and Mach3 the line is straight: no finding. On Centroid Z goes up before X and Y, and down after them; no page says if X and Y go straight together, so that part is looked at, at the higher Z: a warning. On the others no page says anything: a warning. Other rates than equal ones, and the rapids of G28, G30 and G53, are not looked at.
- **G53 in G91** (`machine-move`) is an error and is not run: no page says that the control then goes to the machine position. The tool is taken to stay where it is. On Grbl and grblHAL it is a warning, and the move is run. Mazak has its own rule ([Mazak EIA/ISO](#mazak-eiaiso)). Write `G90 G53`.
- **G53 to a machine Z other than zero** (`machine-height`) is a warning: how high that is over the part is not in the program.
- **A feed move in X or Y at a Z that is not known** (`unknown-z`), for example after a tool change with no new Z, is an error.
- **An arc whose radii differ** on FANUC, Haas and Centroid (`arc-radius`): a warning above both 0.005 mm and 0.1 % of the radius, an error above 0.5 mm. These are the limits of LinuxCNC. On FANUC parameter 3410 gives the limit of your machine.
- **No G90 or G91 before the first move** (`distance-unset`), and **no G17, G18 or G19 before the first arc or cycle** (`plane-unset`): a warning, and G90 and G17 are taken.

The pages are in the [decision](decisions/166-false-passes.md).

## M codes

On LinuxCNC, PathPilot, FANUC, Centroid, Haas, Mach3 and Mach4 an M code gives no message only when a manual page says what it does, and it moves nothing and changes no order of blocks (coolant, chips, overrides, doors).

- One that can move the tool or the part, or jump, is an error (`code-not-interpreted`). An example is the Haas `M96`.
- One that a page names, but that gcode-sim does not follow (Haas `M95`, Centroid `M224`), is an error, and the text says so.
- One that no page names is an error too. On FANUC the builder of the machine gives most of them, so look in the manual of your machine.
- One that switches an output (`M62` to `M65`, on Haas `M21` to `M28`) is a warning (`m-code-unsure`): what hangs on it is not in the program. So is M19 on FANUC, Mach3 and Mach4, where no page or only a macro of the user gives it.

The other controls have lists of their own. The codes with their pages are in `src/m_codes.rs`.

## Subprograms

A subprogram in the same program is run where it is called, as often as the call says. Modes, cycles and the position go on through a call and a return. A move or a finding in a subprogram has the line number of the subprogram.

| Control | Call | Repeats | Nesting | Place |
|---|---|---|---|---|
| FANUC | `M98 P1000 L3` or `M98 P31000` | 1 to 9999 | 5 | anywhere |
| Haas | `M97 P100 L3` (block `N100`), `M98 P1000 L3` | 1 to 99 | 9 | P up to 99999. M97: in the `O` program of the call; M98: anywhere |
| LinuxCNC | `M98 P100 L3`, or `o100 call` | from 0 (skipped) | 10 | M98: below the call; `sub`: before the call |
| PathPilot | `M98 P100 L3`, also `Q3` or `O100`, or `o100 call` | from 1 | 10 | as LinuxCNC |
| Centroid | `M98 P9100 L3` (9100 to 9999) | from 0 (skipped) | 20 | before the call |

The manual pages are in the report (`control_sources`). These are errors (`subprogram`), and the run cannot pass: a subprogram that is not in the program or is there twice, one that calls itself, too deep a nesting, a subprogram with no `M99` (or `endsub`), an `M2` or `M30` in a subprogram, an axis word or another M code in the block of a call, `M99` in the main program, `M99 P` (a jump), and a main program that runs on into the next `O` number. On LinuxCNC and PathPilot a label that is defined twice is an error even when it is not called, and on PathPilot so is an `O` number of more than five digits (`o000009` too). The lines run in subprograms may have 64 MiB in all.

On PathPilot an `M98` may also name an `o100 sub` that ends with `M99`. The two styles do not mix: an `M98` (with `L0` too) is an error on LinuxCNC when the program has a `sub`, and on PathPilot when it has a `call`, `return` or `endsub`.

After `o100 call` only values in brackets are read, each a number or a parameter (`[1.5] [#2]`): they are `#1`, `#2` and so on in the subroutine. Any other text there, a formula too, makes the line a `macro` error, and the call is not run.

Two things are warnings: a Haas `M98` (`subprogram-file`: the control runs a program of its own with that number, so check that it is the same one), and a G code in the block of a call (`call-with-modes`: it is taken to hold in the subprogram).

On Grbl, grblHAL, Mazak, Okuma and SINUMERIK no call is run: each is an error. A call or a return while cutter compensation (G41/G42) is on is a `cutter-comp` error, because no fact says how the control looks ahead through it; G41 to G40 inside one subprogram is run.

On the five controls of the table the closing `%` ends the program. Program text after it is an error (`after-end`), and it is not run. On Grbl, grblHAL, Mach4, Mazak and Okuma no fact says that, so what follows a `%` is run, with a warning (`after-end`). On Mach3 a line that starts with `%` is a comment. SINUMERIK has its own rule ([SINUMERIK](#sinumerik)).

On every control M2 or M30 ends the run. Program text after it is an error (`after-end`) at its first line, also when it is on a `%` line or after one: the program may end too early, or the file has a second program. A subprogram there that was called gives no message, and one that no call runs is a warning. The same holds for a part that a [GOTO](#if-while-and-goto) of the program names. An `endsub` or `return` with no `sub` above it is program text. Blank lines, comments, `%`, and blocks with only M2, M30, M99, M5 or M9 are no program text.

A comment between `M98` and `P` is a comment (`M98 (drill) P9`). `M98 (name)` with no number is an error.

## Blocks with a slash

A block that starts with `/` is run, as with the block delete switch off. The report has one warning for each program (`block-skip`), at the first such block: with the switch on, the part can be another one. When the `/` stands before the end of the program or of a subprogram (`/M30`, `/M99`, `/o9 return`), and other blocks follow before the next end, it is an error: with the switch on, the control runs into blocks that were not checked. After a `/` before a return, an M5 before the next return, or an M30 in place of it, is such a block too, because the caller goes on. A `/` before the start of a subprogram that stands above its call (`/o9 sub`) is an error too, unless each block of the subprogram has one.

## Words that nothing uses

These words are an error (`word-not-read`), because the program asks for something that the part does not show. The list is the whole rule: other lost words, such as an L alone in its block, are not found on every control. The words of [#109](https://github.com/mkinney/nc2sc/issues/109), such as I on a straight move with no G4, are the error `not-simulated`.

- R beside G4, when the block moves nothing.
- I, J or K beside G4, G28, G30, G53 or G50.1. No arc is cut. A G4 may stand beside an arc, which uses the word, but on a straight move beside a G4 the word is an error.
- L beside these codes, or on a G0 or G1 move. On Centroid the L of G28, G30 and G53 is a feed, and is no error. An L beside a G4 is of the canned cycle when the block drills a hole of it.
- I, J or K in a canned cycle that does not read it (`G81 X5. I5.`). A zero is only a warning.
- the centre word across the plane of an arc (K in G17). A zero is only a warning. Centroid and grblHAL ignore the word: a note. Mazak ignores it beside an R, but not on a full circle.

- an E: an error on LinuxCNC, PathPilot and Mach3 (they refuse it, and `X1E1` is not 10), and on Centroid, where it selects a work offset. On Haas it belongs to a G0, and on PathPilot to M59. Else a warning, also on an arc, but not beside an M code or a G code that may take it, such as a cycle.
- P, Q, D or H on a G0 or G1 move with no code that takes it: a warning. The P of G54.1 is the number of the work offset.

Okuma and SINUMERIK refuse each word that they do not read. The reasons are in the [decision](decisions/113-silent-words.md).

Four more things in the text of a program are not passed over (not on Okuma and SINUMERIK):

- **words after a `;`** (`second-block`), such as `G0 X1. ; G0 X2.` or `G1 X5. ; GOTO 10`: they are not run. An error on FANUC and Haas, where a `;` starts no comment, and a warning on Mach3, Mach4, Mazak and Grbl, where no page was found that says it does. Write each block on its own line and a comment in round brackets. A note with a letter and a number, such as `; tool T8`, counts as words. Other text after a `;` is one warning on FANUC and Haas. A `;` at the end of a line is right, and on the other controls a `;` starts a comment. The pages are in the [decision](decisions/204-second-block.md).
- **a comment with no closing bracket** (`comment-open`): the rest of the line is not run. An error on LinuxCNC, PathPilot and Mach3, and on FANUC, where the comment goes on over the next lines; a warning on the others. On FANUC every line of the file is looked at, also one that a jump goes past.
- **an end-of-file mark** (Ctrl-Z) with program text after it (`end-of-file-mark`): a warning.
- **no M2, M30 or closing `%`** (`no-program-end`): a warning, because the file may be cut off.

## Macro variables

On LinuxCNC, PathPilot, FANUC, Haas and Centroid, a line may set a numbered variable (`#1=[#2+1.5]`, alone on its line), and a word may take a variable or a formula in brackets (`G1 X#1 Y[#1/2]`) (#10). The formulas have `+ - * /` and brackets. What no manual page gives for a control is an error (`macro`), and the block is not run:

| | LinuxCNC | PathPilot | FANUC | Haas | Centroid |
|---|---|---|---|---|---|
| Variables | #1 to #5000 | #1 to #5000 | #1 to #33, #100 to #199, #500 to #999; #150 to #199 and #550 to #999 with a warning (`macro-option`), because they are an option | #1 to #33, #100 to #199, #500 to #549, #600 to #699, #800 to #999, #10000 to #10549, #10600 to #10999; #147 to #199 with a warning (`macro-option`), because they are for probe values when the probe option is installed | #1 to #33, #100 to #159 |
| `[#1+#2*3]` | yes | yes | yes | write `[#1+[#2*3]]` | write `[#1+[#2*3]]` |
| `[#1-#2-3]` | yes | yes | write `[[#1-#2]-3]` | write `[[#1-#2]-3]` | write `[[#1-#2]-3]` |
| `X-#1` | write `X[0-#1]` | write `X[0-#1]` | write `X[0-#1]` | yes | write `X[0-#1]` |
| `#1=#2+1` | write `#1=[#2+1]` | write `#1=[#2+1]` | yes, but `/` only in brackets and in [`ATAN[#1]/[#3]`](#functions) | write `#1=[#2+1]` | write `#1=[#2+1]` |
| `#[#1+1]` | yes, and `##1` | yes, and `##1` | yes | yes | no |
| Value in a length word | as it is | as it is | rounded to 0.001 mm or 0.0001 inch, with a warning (`macro-rounding`), because the step is a setting | rounded to 0.001 mm or 0.0001 inch | as it is |

- **A variable with no value is an error** on every control, also where the control takes 0 (LinuxCNC, Centroid) or leaves the word out (FANUC, Haas). So is one that the operator or another program has set before. A variable whose statement is not run has no value afterwards; when it is not clear which one the line sets, none has.
- Where a value is rounded, an angle (the R of a G68) is rounded to 0.001 degree, in inch too. Under G16 of FANUC the Y is an angle too, but no page was found for its step: a Y from a variable with more than 3 decimals is an error there. Round it in the program.
- **A line with `#`, `[` or `=` after a number or a sign that has no letter** (`2 #1=5.`, `/2 #1=5.`) is an error. A block skip with a number (`/2`) is not read yet.
- **Two names on Haas:** `#10100` and `#100` are one variable, and so are the others of #100 to #199, #500 to #549, #600 to #699 and #800 to #999 with the number 10000 above them.
- A comment may stand before the assignment (`(depth) #1=5.`). On FANUC and Centroid no page was found that says so: it is run with a warning (`macro-place`).
- **An assignment on the line of an O number** (`O50 #1=-2.`) is run on FANUC, Haas and Centroid with the warning `macro-place`, because no page was found that says that the control does it. On LinuxCNC and PathPilot it is an error.
- A variable may be in the words X, Y, Z, I, J, K, R, Q, F and S, and as a whole number in T, D and H. An F of zero or less, and an S below zero, is an error there. In G, M, N, O, P and L, in the K of a FANUC cycle, and in the block of a subprogram call or return it is an error.
- `o100 call [1.5]` sets `#1` in the subroutine; the caller has its own `#1` to `#30` again afterwards. One that the call does not give has no value. A value in the call that is not known (`[#7]` with no value, `[#5221]`) is an error at the call, also when the subroutine does not use it. M98 and M97 leave the variables as they are, but on PathPilot `#1` to `#30` have no value in and after an M98, and again in each repeat of it (`L2`). The value of an `o100 endsub [#1]` or `return [#1]` must be known too, although nothing reads it yet.
- **A block with `/`** that uses a variable is run, with the warning of [these blocks](#blocks-with-a-slash). So are a call with `/` (`/M98 P50`) and a line with `/` that sets a variable (`/#100=-5.`). The switch skips all of these lines or none, so the variable is known in the other lines and calls with `/`. In a line without one it has another value with the switch on: a use there is an error, until a line without `/` sets it again.
- **IF, WHILE and GOTO** are run on [FANUC and Haas](#if-while-and-goto) and are errors on the other controls.
- **Functions** (SIN, SQRT, FIX) are read on [FANUC and Haas](#functions) and are errors on the other controls.
- **Errors on every control:** MOD, `**`, a comparison outside a condition, parameters with a name (`#<depth>`), system variables, `#0`, a setting with its `/` behind a comment (`(a) /#1=5.`) or on the line of an O number, and a division by zero.
- On Grbl, grblHAL, Mach3, Mach4 and Mazak every line with a variable is an error.

The reasons are in the [decision](decisions/10-macro-variables.md).

### Functions

On FANUC and Haas a formula may use functions (#205), such as `#3=SQRT[[#1*#1]+[#2*#2]]` or `G0 X[10.*COS[#1*60.]]`. Angles are in degrees.

| Function | FANUC | Haas |
|---|---|---|
| SIN, COS, TAN, SQRT, ABS | yes | yes |
| ASIN | of 0 to 1 | of 0 to 1 |
| ACOS | of -1 to 1 | of 0 to 1 |
| `ATAN[#1]` | yes | of 0 and more |
| `ATAN[#1]/[#2]`, the angle of two sides | when the first is not negative | no |
| FIX (cuts off the decimals) | yes | yes |
| ROUND (to the nearest whole number) | in a setting or a condition | in a setting or a condition |
| FUP (to the next whole number, away from zero), LN, EXP | yes | no |
| Short names | SQR, ATN, RND, RO, FI | no |

- **An angle that depends on a setting** is an error: a FANUC gives `ASIN[-0.5]` as -30 or as 330 degrees. For Haas no page was found that gives the range.
- **FIX and FUP of a whole number** are a warning (`macro-rounding`): a control may have 1.999999 where the computer has 2, and FIX then gives 1. Write `FIX[#1+0.001]`. Each such line has its own warning, and only one when a loop runs it many times. A value that is nearly whole, but not quite, is an error. So is ROUND of a half (`ROUND[2.5]`).
- **A comparison of two equal values**, one of them from a function such as SQRT or ATAN, is a warning (`macro-rounding`): in `IF [SQRT[#1] EQ 2.]` the control may have 1.999999, and then goes the other way. This also holds when the value comes through a variable or a G65. Compare with a value between two steps (`[#1 GT 1.999]`), or write `[ABS[#1-2.] LT 0.001]` for EQ.
- **ROUND in a word** (`X[ROUND[#1]]`) is an error: there it rounds to the step of the address. The value of a word is rounded to that step in any case, so leave the ROUND out.
- In a word a function stands in brackets: `X[SIN[30.]]`, not `XSIN[30.]`.
- A minus sign before a function (`-SIN[30.]`) is an error: write `[0-SIN[30.]]`.
- **Errors:** `ATAN[#1,#2]`, a second form that FANUC gives and that is not read yet (write `ATAN[#1]/[#2]`), a function with no value there (`SQRT[-1.]`, `TAN[90.]`), EXP of more than 110, POW, ADP, BIN, BCD, and MOD, AND, OR and XOR between two values.

The reasons are in the [decision](decisions/205-macro-functions.md).

### Macro calls with G65

On FANUC, Haas and Centroid, `G65 P9100 X1.5 Z-#100` runs the macro O9100 of the same program (#10). The words of the line move nothing. Each letter sets a variable of the macro: A, B, C are #1 to #3, I, J, K are #4 to #6, D, E, F are #7 to #9, H is #11, M is #13, and Q to Z are #17 to #26.

- **The macro has its own #1 to #33.** The caller has its values again after the M99. A letter that the call does not give leaves its variable with no value, and a use of it is an error, also on Centroid, where it is 0. The variables from #100 on are shared.
- **A value** is a number, a variable or a formula in brackets, by the rules above. One that is not known is an error at the call, also when the macro does not use it. A number needs its decimal point on FANUC and Haas (`X7.`), because the control may read `X7` as 0.007. On Haas D, E, F, H, S and T may be written without it. A formula with more than 3 decimals (4 in inch) is passed on as it is, with a warning (`macro-rounding`) on FANUC and Haas.
- **L repeats the macro:** 1 to 999999999 on FANUC, 1 to 9999 on Haas. On Centroid L0 skips the call. On Haas the variables go on from one run to the next. For FANUC and Centroid no page was found, so a variable of #1 to #33 that the macro has changed has no value in the next run.
- **The macro** is a program number, as for M98: up to four digits on FANUC, up to five on Haas, and on Centroid O9100 to O9999, above the call. A macro that is not in the file is an error (`subprogram`), such as a probing cycle of the machine.
- **Errors** (`subprogram`): a word before the G65, but not a `/` or an N with a block number in digits only (`N10 #100=1. G65 P9100` is an error); a letter that is there twice; I, J and K in another order; G, N or O behind the G65; a P or an L from a variable; M on Haas, where it is a value on one page and an M code on another.
- On LinuxCNC, PathPilot and the other controls G65 is an error, and so are G66 and a G or M code that calls a macro.

### IF, WHILE and GOTO

On FANUC and Haas a program may choose its next line (#202). gcode-sim follows it with the values that the program sets, as the control does:

| Statement | What it does |
|---|---|
| `GOTO 10` | Goes to the block that starts with N10, above or below |
| `IF [#1 GT 2] GOTO 10` | The same, when the condition is true |
| `IF [#1 GT 2] THEN #1=2.` | Sets the variable, when the condition is true |
| `WHILE [#1 LT 5] DO1` ... `END1` | Runs the lines between them as long as the condition is true. The number is 1, 2 or 3, and a loop inside another one needs another number |
| `DO1` ... `END1` | Runs the lines again until a GOTO leaves them |

- **A condition** is two values with EQ (equal), NE (not equal), GT (greater), GE (greater or equal), LT (less) or LE (less or equal) between them. A formula in it needs brackets of its own: `[[#1+1.] GT #2]`.
- **Only the lines that this run comes to are checked.** The report says so with a note (`macro-path`). When you change a value at the top of the program, check it again.
- **Two values that are almost the same** are an error, because the control may round otherwise. Ten steps of 0.1 do not give exactly 1 in a computer: write `[#1 LT 0.95]`, not `[#1 LT 1.]`. Two values that are exactly the same are a warning when one comes from [a function](#functions).
- **A loop with no end** is stopped with an error (`too-large`, or `too-many-moves`), after a million jumps back, at the most moves, or when more than 4 million lines are run again. Its cut is ended early too (`too-much-work`).
- **With [a bar in an A axis](#a-bar-in-an-a-axis-indexed)** each turn in a loop is made and checked in each run of it, so `G0 A[#1*60.]` in a loop cuts six sides. A turn that is jumped over is not made. After a million turns of A the run ends with an error (`too-large`), also in a program with no loop.
- **Errors** (`macro`): a condition with a variable that has no value; a block number that is missing, that two blocks of the program have, or that is not the first word of its line; a jump into a loop from outside; a DO and an END that do not pair; a line of these with a `/` or a comment before it; a number from a variable (`GOTO #1`); AND, OR and XOR; and after THEN anything but the setting of a variable. On Haas, text after a false condition is passed over. After a jump or loop that is not followed, the lines are run in the order in which they stand, and no later jump is run.
- A jump while G41 or G42 is on ends the compensation with an error, as a subprogram call does.

The reasons are in the [decision](decisions/202-macro-control-flow.md).

## Mazak EIA/ISO

`--control mazak` reads EIA/ISO programs (#7). A MAZATROL conversational program is not read, and a call of one (M98) is an error. The facts are from the MAZATROL MATRIX manual for machining centers, and for the M codes and the T word also from the FUSION 640M manual. The list of codes is closed: a G or M code that is not in this table is an error, and the block of such a G code is not run.

| Read | Notes |
|---|---|
| G0, G1, G2, G3 | I, J and K from the arc start, or R (negative for more than 180 degrees). When both are given, R is used, but a full circle (the end is the start) takes I, J and K |
| G17 to G19, G20, G21, G90, G91 | A parameter sets the plane and G90 or G91 at power-on, so a move before G90 or G91, and an arc or a cycle before G17 to G19, is an error |
| G54 to G59, G54.1 P1 to P300 | All taken as one zero. G54.1 with no P, or with P0, is P1 |
| G73, G74, G76, G81 to G86, G88, G89, G80, G98, G99 | L is the number of repeats; L0 stores Z and R and drills nothing |
| G28, G30, G53 | With axis words. G53 in G91 is an error, because it is an incremental move here |
| T with 1 to 3 digits, M6 | T0101 is an error: with more digits, T may also hold an offset or a group |
| No effect on the path | G4 (also with X), G40, G43, G49 (a warning), G50, G50.1, G61, G61.1, G64, G69, G93 to G95, M0, M1, M7 to M9, M19 |
| M3, M4, M5, M2, M30 | The spindle, and the end of the program |

Errors, for example: X, Y, Z, I, J, K, R or L twice in one block (`word-twice`: the block is not run), the corner words `,R` and `,C`, G41 and G42 (the path is simulated as programmed), the tapping codes G63, G84.2 and G84.3, G10, G52, G68, G92, G87 (it cuts upward), M97, M98 and M99, D or K in a cycle, R, D, K or L in a G4, G28, G30, G50.1 or G53 block while a cycle is in force, a cycle or arc code in one block with G28, G30 or G53, M0 or M1 in a cycle block, a cycle block with Z or R but no X or Y (add L0 to only store them), G90 and G91 words mixed in one block (the R of a cycle counts too), a hole in G91 with a Z or R kept from G90, or the other way round, and a cycle that starts below R. No fact gives the limit of this control's arc radius check (parameter F19 sets it), so LinuxCNC's is used. The reasons are in the [decision](decisions/7-mazak-eia.md).

## SINUMERIK

`--control sinumerik` reads a first part of the language of the SINUMERIK 828D (#5). It is closed by default: what is not in this table is an error, never skipped. Its block is not run and changes no mode or unit; the tool's position and the motion code are then not known until the program gives them again, and neither is a tool that the block selects or loads, or may (`M=R1`). Only G41, G42, another D and another M code leave the moves running, with the error.

| Read | Notes |
|---|---|
| G0, G1, G2, G3 | Axis words as `X10`, `X=10`, `X=AC(10)` (absolute) or `X=IC(10)` (incremental) |
| Arcs | `CR=` (negative for more than 180 degrees), or I, J and K from the start point, `I=AC()` for an absolute centre. With a centre and no end point it is a full circle. `TURN=` adds full circles |
| G70, G700 / G71, G710 | Inch / millimetre |
| G90, G91, G17, G18, G19 | A move in G18 or G19 is run, and is an error: the plane decides the axis of the tool length |
| G54 to G57, G505 to G599 | All taken as one zero. A move after G500 (no work offset) is an error |
| G53, G153, SUPA | A move to a machine position, for its own block |
| T with a number, M6, D1 | A move after D0, and any other D, is an error |
| No effect on the path | G4, G9, G40, G60, G601 to G603, G64 (a note: the control rounds corners), G93 to G95, F, S, N, M0, M1, M7 to M9, M40 to M45, MSG, WORKPIECE, a first line with only `%` and a name (`%_N_PART_MPF`; with more text on it, it is read as a block), comments after `;` |
| M3, M4, M5, M19 | The spindle |
| M2, M17, M30 | The end of the run. Program text after it is not run, and is an error (`after-end`): a file with a subprogram first (it ends with M17) does not run its main program. Blank lines, comments and a line with only `%` and a name are no error |

Errors, for example: `T="NAME"`, G41 and G42, G58 and G59 (their meaning differs between SINUMERIK controls), G74, G75, thread codes (G33, G63, G331, G332), CYCLE and MCALL, TRANS, ROT and the other frames, R parameters and expressions, subprogram calls, a comment in brackets. No fact gives the limit of this control's arc radius check, so LinuxCNC's is used. A block that starts with `/` is run, with a warning ([Blocks with a slash](#blocks-with-a-slash)). The reasons are in the [decision](decisions/5-sinumerik.md).

## Okuma OSP

`--control okuma` (or `osp`) reads programs for Okuma machining centers with its own reader (`src/okuma.rs`, [decision](decisions/8-okuma-osp.md)). It takes no code meaning from FANUC, and it is closed: a word, code or line that is not in this list is an error, its block is not run, and the position is not known until the program gives a motion code and X, Y and Z again.

- **Moves:** G0, G1, G2, G3 with X, Y, Z; G17 to G19; G90, G91; G4 with one time from 0.01 to 99999.999 s in F or P; G30 P1 to P32 (home, all axes). A program must give G90 or G91 before it moves, and G17, G18 or G19 before an arc: a parameter of the control decides them at power-on.
- **Arcs:** I, J and K are incremental from the start in G90 and in G91. An arc whose start and end radii differ by 0.020 mm or more is an error (`arc-radius`), in inch programs too. That is the standard value of a control parameter; the machine's own may differ. Errors too, because the control refuses them or a parameter decides: R with I, J or K; R0; R with no end point; R less than half the distance to the end point; one axis of the plane only; a helix of one turn, also when its end is not exactly its start but in the same direction from the centre. A full circle whose block names the third axis where it already is (`Z-1.` at Z-1) is no helix, but it is an error when that Z was written with another work offset or tool length offset, or when the tool has moved under another length offset since and no Z in G90 came after it: the same number may then be another place. An arc with an end point is an error too when its start in the plane was written with another work offset or, for Z, another length offset.
- **Work offsets:** `G15 Hn` for its own block and the blocks after it, `G16 Hn` for its own block, H0 for machine coordinates (a rapid move only). The report lists them; all are taken as one zero. With no G15 the control keeps the one used last, a warning.
- **Tool length:** `G56 Hn` is the length offset of Z, and G53 cancels it. A move of Z, an arc in G18 or G19 included, with no G56 (H1 or higher) since the start, the last tool change or G53 is an error (`tool-length`). The length itself is not simulated.
- **Units:** G20 and G21 only confirm the unit that the control is set to, so a program that names both is an error. Write the decimal point: without it, a parameter may make the control read the smallest unit.
- **Other codes that are read:** G40, G43 and G50 (they cancel), G61, G64, G80, G94, G95; M0 to M9 (a parameter selects if M0 and M1 stop the spindle, so it is taken as stopped after them: a cut before the next M3 or M4 is an error, `cut-spindle-off`), M12, M19, M30, M40 to M43, M50, M51, M59. G41 and G42 are errors, and the path is run as programmed, as on Mazak.
- **Block skip:** `/`, `/1`, `/2` and `/3`, also after a sequence name (`N1 /G0 X5.`): the block is run, with a warning (`block-skip`).
- **Not read, so errors:** every fixed cycle (G73 to G89 and the tapping cycles), G54, G55 and G57 to G59 (length offsets of other axes), G11, G51, G62, G92, `CALL`, `MODIN`, `GOTO`, `IF`, `RTS`, variables, `HA`/`HB`/`HC`, a line that starts with `$`, and names such as `NLAP`. A code is not rounded: `G1.01` is an error, not G1. An `O` name is read at the start of the program only.

## How the deviation is measured

The stock is a Z-dexel grid: one material column for each XY cell. For each column, gcode-sim takes the top of its material and measures the distance to the nearest model surface. The point is an over-cut when it lies inside the model and material left when it lies outside. Model material that is gone above the top is an over-cut too, so a deep gouge is found when its floor is near another surface of the model. A wall is found to within half a cell, so use a resolution no larger than the tolerance. A tool with a radius under about 0.71 of a cell can fall between the columns and cut nothing, so it is an error when it goes into the stock (`grid-too-coarse`): use a finer `--res`. Far from zero in X or Y, where the numbers of an STL file are coarse, a grid too fine for them is refused with the smallest `--res` that works (0.03125 mm at 40,000 mm), also when no STL is written. Far from zero in Z, the tops in the STL and 3MF are rounded to STL numbers (0.004 mm apart at 40,000 mm), and material thinner than one such step is written one step high; only a film under 0.0005 mm is left out, as everywhere.

The stock must hold the model: when the model reaches out of it by more than the tolerance, the run fails (`model-outside-stock`). Check `--stock` and `--model-offset` then.

Material over the model that the program never cut fails the run, because a missing operation looks exactly like that. When another setup removes it, name its rectangle with `--other-setup`; the report lists each rectangle and how many columns it excused (`uncut_columns_excluded`). Inside a rectangle, an over-cut and material left by a cut of this program still fail.

## Cycle time

```sh
gcode-sim part.nc --control haas --stock 100,80,20 --format brief --time \
    --rapid 15000,15000,8000 --tool-change 6
```

`--time` prints, in the brief output, how long the program takes and where: a table for each tool and each operation, and the ten longest stretches with their lines. The JSON report always has it (`time`). It is an estimate, it changes no verdict, and it gives no advice on feeds or speeds.

- **Cutting** is a feed move that removes metal or cuts a thread. **Air** is a feed move that removes nothing: an approach, a retract at feed, or a pass over metal that is already gone. A move that cuts for a part of its length counts as cutting. The feed of a tool with no shape has a column of its own.
- `--rapid <mm/min>` or `--rapid X,Y,Z`: the rapid rate of the machine. The axis that takes longest gives the time of a move. `--tool-change <s>`: the time of one tool change. Take both from the machine's manual, or measure them. Without them, 10,000 mm/min and 10 s are assumed. They are round numbers, not those of a machine, and the output says `assumed`.
- An operation starts at a tool change or at an `(OPERATION: ...)` comment. A tool change belongs to the operation that it starts, and a dwell after the comment to the operation of that comment.
- A stretch is a run of moves of one kind, with one tool, in one operation. A dwell is one too; a tool change is not.
- G94, G95 (with S) and G93 are followed, and a tapping feed is the pitch times S. The time of a G4, and of the P of a cycle that dwells, is in the unit of the control: for example, on Haas `P500` is 0.5 s and `P2.` is 2 s.
- An F with no decimal point is taken in whole units, and a note says so where a setting of the control can read it in a smaller one: on Haas, Mazak and Okuma, and on FANUC in inch, G93 or G95. Write the decimal point.
- On Haas, the J of a tapping cycle is how many times faster the tap comes out than it goes in. With no J a setting decides: the way out is timed as the way in, with a note.

What has no time is listed under the tables with its count and its first line: a feed move with no feed in force, a dwell whose unit no fact settles (every G4 on Mach3 and Mazak), the way out and back of each peck of G73 and G83, moves to a machine position, M0 and M1. Acceleration, corners, the start and stop of the spindle and overrides are never in it, so the machine is usually slower. The reasons are in the [decision](decisions/21-cycle-time.md).

## Machine travel

An over-travel alarm in the middle of a job costs a setup. gcode-sim has no machine built in: take the numbers from the machine's manual and from the offset pages of the control. All of them are in mm, also for an inch program.

```sh
# does the program fit on the machine at all?
gcode-sim part.nc --control haas --stock 100,80,20 --travel 700,400,500
# does it fit where the part sits on the table?
gcode-sim part.nc --control haas --stock 100,80,20 --travel -700,-400,-500,0,0,0 \
    --work-offset G54=-350,-200,-450 --tool-length T1=100 --tool-length T2=85
```

- `--travel X,Y,Z`: the length of the travel of each axis. The distance between the lowest and the highest position of the program must fit in it.
- `--travel xmin,ymin,zmin,xmax,ymax,zmax`: the lowest and the highest machine position of each axis. G53 positions are checked against them too. With `X,Y,Z` they are not checked, and a warning (`travel-g53`) says so.
- `--work-offset G54=X,Y,Z` (repeatable): the machine position of the program zero, as on the offset page. Then each move is checked against the limits. It needs `--travel` with 6 numbers, because a length alone does not say where machine zero is. The names are `G54` to `G59`, `G59.1` to `G59.3` and `"G54.1 P3"` (also `"G54 P3"` when the program writes it so). On Okuma they are `"G15 H1"` to `"G15 H200"`: G16 Hn is offset n for its own block, and a move before the first G15 is in the offset that the control used last, so with `--work-offset` it is an error. On Centroid and FANUC, a G54 in one block with a dwell, a cycle, a subprogram call, a G51 or a G8 and a whole P is an error with `--travel`: the P can be of either. So is a G54.1 in the block of a G51 that scales by P, and a G54 with a P in a block that runs a cycle kept from an earlier block.
- `--tool-length T1=100` (repeatable): the length offset of the tool. The machine position of Z is the program's Z, plus the Z of the work offset, plus this length. `T0` is what is in the spindle before the first tool change; on Grbl, which has none, the tool of the first `T` is there from the start. The length is taken to be in force (G43) in the whole program.
- Leave the Z out (`G54=X,Y`) when you do not know the lengths: X and Y are then checked by position and Z by size.

What fails the run: a position past a limit, or an extent that is longer than the travel (`travel`); a work offset of the program with no `--work-offset` when another one has it (`travel-work-offset`); a tool with no length when the offset has a Z (`travel-tool-length`). A note (`travel-size-only`) names each axis that was compared by size only. A program that passes by size can still go past a limit when the part is not in the middle. The H of the program is not used as a length: `--tool-length` must be the length of the offset that the program uses with that tool. The H need not be the T number, but one tool with two different H (on Okuma, of G56) is an error (`travel-tool-length`). So is a tool with an H and a G43.1, or with two different G43.1, on LinuxCNC and PathPilot. H0 is no offset, but on LinuxCNC, PathPilot and grblHAL it is read as the tool's own, as G43 with no H is. On Grbl, an arc that starts at a position of another work offset is an error (`arc`), and as it is not known if Grbl runs its block, the travel of the lines after it is not checked for sure. On SINUMERIK the travel is not checked yet: `--travel` is one error (`travel`), and the report has no `travel`.

With or without `--travel`, an arc that starts at a number of one work offset and takes its end or its absolute centre from another is an error (`arc`), because its shape depends on the distance between the two: move both axes of the arc in the new work offset first. A helix whose other axis (Z in G17) comes from another work offset is a warning (`arc-work-offset`; with `--travel` an error).

Each work offset is measured apart, and so is Z for each tool. A position belongs to the work offset in force when the program wrote it. An axis that a block does not name keeps its position. Under a rotation, mirror, polar coordinates or scaling, the position is where the transform puts the tool. With `--travel`, a G68 or G51 that takes its centre from a position of another work offset is an error (`not-simulated`): give X and Y. With cutter compensation the position is that of the tool centre, not the programmed one; a compensated move after the lead-in from a position of another work offset is an error (`cutter-comp`), because its direction is not known. After M61, Z belongs to the tool before it until the program writes a Z. When G98 returns to the higher of two levels of different work offsets or tools and the Z of one is not given, that level is not known: a move of Z from there without an absolute Z is an error (`travel-work-offset`). The intermediate point of G28 and G30 is checked; the home position itself is not, because the program does not say where it is.

In a canned cycle in G91, R counts from the Z before the first hole on FANUC, Centroid and Mazak, and from where the tool is on LinuxCNC and PathPilot, so there each block after a G99 goes on from the R before it. For Haas and grblHAL no fact says which: the first is taken, a block where the two differ is a warning (`cycle`), and with `--travel` the other one past the travel is a warning too (`travel`, "possibly too far"). The shift at the bottom of a bore (G76) is checked in X and Y but not cut: by Q to each side, because a setting of the control has its direction, and by I and J on Haas as they are. A place that the tool can reach by such a setting is an error (`travel`, "can go to"), and is not in `extents_mm`. On FANUC, Haas and Mazak a Q, I or J there without a decimal point (`Q500`) may be in the smallest unit: that size past the travel is an error, and the size in whole units a warning. The Q of an earlier block beside I and J on Haas, and the Q of a block with K0 on FANUC, give a warning too. A back bore (G87 on FANUC, with Z above R) is refused (`cycle`), so its shift is not checked. On Haas, G83, and G73 with K and Q, go above R by Setting 52, which the program does not show: a note (`travel-setting`) says that it is not checked. The reasons are in [120-travel-in-cycles.md](decisions/120-travel-in-cycles.md).

The report has the result in `travel`: `machine_mm`, `extents_mm` (for each work offset and axis the lowest and the highest program position with their lines, and `checked`: `position` or `size`) and `lines_outside`. Without `--travel` the report has no `travel`.

## Rotation, mirror, polar coordinates and scaling

gcode-sim moves the path to where the control puts it, arcs and drilling cycles included, and says in a note (`transform`) what it applied.

| | FANUC | Haas | Centroid |
|---|---|---|---|
| Rotation | `G68 X Y R`, `G69` | `G68 X Y R`, `G69` | `G68 X Y R`, `G69` |
| Mirror | `G51.1 X Y`, `G50.1 X Y` | `G101 X0. Y0.`, `G100 X0. Y0.` | a negative I or J on `G51` |
| Polar coordinates | `G16`, `G15` | error | error |
| Scaling | `G51 X Y Z P`, `G50` | `G51 X Y Z P`, `G50` | `G51 X Y Z I J K`, `G50` |

On LinuxCNC, PathPilot, Grbl, grblHAL and Mazak each of these codes that starts one is an error. So it is on Okuma, but for `G15` and `G16`, which select a work offset there.

Each of these is an error, so the run cannot pass:

- two transforms at the same time (a mirror of the second axis is allowed), and a start code in G91;
- a rotation or polar coordinates outside G17, and a change of the plane under them;
- a word that the control would take from a setting: `G68` with no R, on Centroid `G68` without both X and Y and `G51` without the X, Y or Z of an axis that it scales or mirrors (`G51 X0 I-1` is enough for X), `G51` with no P, a P with no decimal point;
- G28, G30, G53 and a work offset under a rotation, mirror or scaling;
- G4, G28, G30 or G53 in the block of a start code, or of a mirror cancel, because both take the words of the block;
- on FANUC, a `G50.1` block with X, Y or Z not zero, or with any Z beside a motion code (`G1 G50.1 X0. Z0.`), because the word may be a move: write the move in its own block;
- while G2 or G3 is in force, R in the block of a `G51`, and R, I, J or K in the block of a `G51.1` or `G50.1`, because they are the words of an arc;
- a start code other than G16, or a mirror cancel, while a canned cycle is in force (write `G80` first), because the cycle drills on the same words;
- cutter compensation (G41, G42) together with any of these, in either order;
- on FANUC, polar coordinates together with AI contour control (`G5.1 Q1`, `G8 P1`);
- a centre of the transform more than 1 km from zero, and an arc whose own centre is that far away, as it is programmed or where the transform puts it;
- a start code and its cancel in one block (`G68 X0. Y0. R90. G69`). On FANUC, which runs the last code of a group, the cancel before the start is read (`G69 G68 X0. Y0. R90.`), but not for the mirror;
- a `G68` or `G51` with no centre, or a part of it, right after a cancel: no fact says which position the control takes then. Give the centre, or make a G90 move first. After a rotation, mirror or scaling that move must name each axis that the centre is taken from, also when other moves came in between: after `G50` and `G0 X2. Y3.`, a Haas `G51 X0. Y0. P2.` is an error until a G90 move gives Z;
- a Z in a block with `G43` and `G51`, because it may be a move or the centre;
- a first move after a start or an end (of a rotation, mirror or scaling; polar coordinates only need both a radius and an angle) that is incremental on any axis (Z too), that is an arc in any plane, or (after `G68`) that has only one of X and Y. A cycle with a repeat count of 0 does not count as that move. Nor does `G91 G28 Z0.` when the transform did not touch Z (a rotation, a mirror). Right after a scaling of Z that block is an error, and so is `G91 G28 X0. Y0.` after a rotation: the control may go on from another value, so give the axis in a G90 move first. After the others, an axis that the first move leaves out is taken to stay where it is, with a warning;
- an axis whose value a start or an end changed (of a rotation, mirror or scaling), until a move in G90 names it: that axis in G91 (also `G91 G28 Z0.`), an arc in a plane with that axis, and a cycle when it is Z. A cycle block with a repeat count of 0 drills nothing, so it is no error, and Z is still not known for the next hole. No fact says if the control goes on from the value that the program wrote before the change, or from the one that gives the place of the tool after it. A move of the other axes in between does not change that, nor does the end of a subprogram, a new tool, a second `G51` or a `G28` with no axis. Give the axis first, for example Z with `G90 G0 Z...`. An axis whose two values are the same, such as Z after a rotation, a mirror or a scaling of X and Y alone, is not meant ([the end of a scaling](decisions/117-axis-open-after-scaling.md), [the other changes](decisions/238-axis-open-after-every-change.md));
- an arc under uneven scaling, an arc with I, J or K in polar coordinates (also with R), and a cycle with Z scaled on a control other than Haas;
- a Haas mirror about a point that is not zero, because the manual describes it in two ways.

FANUC scales only the axes that a parameter names: gcode-sim scales X, Y and Z, with a warning.

## A bar in an A axis (indexed)

For a small mill with a rotary axis along X. The program turns the bar with `G0 A...` while the tool is up, and then cuts at that angle. This works on the command line only; the web page and the SolidCraft plugin cannot do it yet and refuse the A word.

**A clean run is not proof that the program is safe.** It says that gcode-sim found nothing wrong with the bar, the tools and the places that you gave it. Before the first real cut, run the program in the air, with the tool well above the bar and a hand on the feed hold.

```sh
gcode-sim part.nc --control linuxcnc --tools tools.txt --a90-top front \
    --bar round,28 --bar-x -110,0 --chuck 80,-110 --spindle-nose 60 \
    --model part.step --out sim/ --format brief
```

**1. Which way does A turn on your machine?** This is the mistake that costs the most: with the wrong way round, a clean run is for another part. Move the tool far away. Turn A from 0 to 90 at the machine, and look at the side of the bar that was toward you (the front, Y-).

- It is on top now: `--a90-top front`.
- The side that was at the back (Y+) is on top: `--a90-top back`.

Without this option nothing runs, because no manual page that we have settles it, and on a kit the wiring decides. Haas is the one exception: its rotary manual gives the direction (96-8260 p.29), and the front comes on top. Look all the same: a setting can mirror A. The report repeats in plain words which side it took.

**2. Measure the bar and the chuck.** All in mm, in the coordinates of the work offset that the program uses, with A at 0:

| Option | What it is |
|---|---|
| `--bar round,28` or `--bar square,25` | The bar: its diameter, or the width of a side. A square bar has a flat side on top at A0 |
| `--bar-x -110,0` | The X of its two ends: the chuck's face and the free end. Only the part that sticks out counts |
| `--a-line 0,0` | The Y and Z of the line that A turns about. Without it: Y0 Z0, the middle of the bar |
| `--chuck 80,-110` | The chuck: its diameter over everything that turns, jaws included, and the X of its front face |
| `--tailstock 20,0` | The tailstock, in the same way, if there is one |
| `--spindle-nose 60` | The diameter of the spindle nose. It is above the holder, so it needs the holder |
| `--through 2` | How far a tool may come out below the bar, when a hole goes through |
| `--cut-off -80` | The X where you saw the part off the bar later. Give it twice for a part between two saw cuts. It needs `--model` |

**3. Give the holder and the flutes** of each tool in the tools list: `1 flat 6 flute=15 stickout=25 holder=30x40`. Without them, and without `--chuck` and `--spindle-nose`, those parts are not checked, and the report says so.

**4. Read the report.** What fails the run, besides the errors of a 3-axis run (the text ends with the angle, such as `(A90)`):

| Finding | What to do |
|---|---|
| `a-turns-low` | A turns while the cutter, the shank, the holder or the spindle nose is inside the circle that the bar or the chuck sweeps, also in a whole turn (`A360.` after `A0.`). Go up to the Z that the text gives before the `G0 A` |
| `chuck-hit`, `tailstock-hit` | A part of the tool goes into it: a longer stick-out, a smaller holder, or more bar out of the chuck |
| `past-far-side` | The tip comes out below the bar, where the chuck, a support or the table can be |
| `axis-not-simulated` | An A word that is not a plain turn: in a feed move, an arc, a cycle or a call, with cutter compensation on, with no decimal point on Haas and FANUC, or negative on FANUC. All feed moves, arcs and cycles that turn A are one error, at the first one, with their count: nothing is cut or checked from such a block to the next `G0` with an angle. B, C, U, V and W are always errors |
| `a-not-known` | The tool goes to the bar after an A word that was not read, or after a `G28` that moved A. Write `G0 A0.` first |
| `a-work-offsets` | More than one work offset, or a cut before the program names one: the line of A is given for one only |

**Read the last line too.** `PASS, BUT the room at 2 of 5 turns of A was not judged` is not a clean run: at those turns nothing says how high the tool is, and the bar can hit it. Each one is the warning `a-turn-not-judged`, with the reason and what to give or write. The line `turns of A` has the count, and every turn that is in no warning was judged.

| Where Z is at the turn | What gcode-sim does |
|---|---|
| At a Z of the program, with the length offset (G43) of the tool in force | It judges the turn |
| At a `G53` position; on Haas also after `G28` or a tool change to another tool, which end at machine zero | It judges the turn when you give `--travel` with 6 numbers, `--work-offset G54=X,Y,Z` and `--tool-length T1=<mm>`; without them, the warning |
| After `G28` or `G30` on the other controls, after a tool change, before the first Z of the program | The warning: that place is in the control and not in the program. Write a Z of the work offset before the `G0 A` |
| At a Z that was written with no length offset, or with that of another tool, or before the program names its work offset | The warning. With `--tool-length` a Z with no length offset is judged as the height of the spindle. A program with one tool and no G43 at all is read as a tool that was set by hand |

These are warnings or notes: the program cuts before it gives A an angle (`a-not-set`), a `G28` with no axis letter, which also turns A (`a-goes-home`), a tool change that can turn A (`a-tool-change`), and a chuck that was not checked (`chuck-not-checked`).

**The model** is the finished part with A at 0, in the same coordinates. The bar and the model are compared from each angle of the program and from A0, A90, A180 and A270, so a wrong direction or angle shows as over-cut and as metal left. The brief output has a line for each angle: whether the program cuts there, over-cut, under-cut and metal left. Many equal sides that are out of tolerance and `not cut` are a program that is not finished; one side that is wrong is more often a wrong `G0 A`.

**A part that is the same both ways** (four equal flats, for example) passes with A turning either way. The report then has the note `a-direction-not-proven`: the PASS says nothing about `--a90-top`, so only the look at the machine in step 1 does.

**The rest of the bar.** When you saw the part off later, give the X of the saw cut with `--cut-off`: the bar past it is not compared with the model, so a slot may run on into it. The part itself is compared as before. An X with the model on both sides of it is the error `cut-off-in-part`, and two of them on one side of it are the warning `cut-off-one-side`: only the nearer one counts. Everything else (the chuck, the holder, the rapids) is still checked on the whole bar, and the written part shows all of it. You can also give the rest to another setup with `--other-setup` (its Y does not count here). The part is written as STL and 3MF; there is no colour map for a bar yet, and `--rebuild` and `--probe` do not work with `--bar`.

### Several programs on one bar

When one program cuts what another one left, name the earlier ones with `--before`, in the order in which they run:

```sh
gcode-sim finish.nc --before rough.nc --before drill.nc --control linuxcnc --tools tools.txt \
    --a90-top front --bar round,28 --bar-x -110,0 --model part.step --out sim/ --format brief
```

All of them are checked, and an error in one fails the run: its text ends with the name, such as `(in rough.nc)`. The part, the comparison with the model and the names of the files are those after the last program, and so is the cycle time. The programs share the options, the tools list and one work offset, and the bar must stay where it is in the chuck. Name the work offset in each program: one that cuts and names none is the error `a-work-offsets` beside one that names `G54`. A T number whose comments say two tools in two programs is the error `tool-comments-disagree`: give that tool in `--tools`. When no program takes a tool length offset (G43), programs with one tool each are read as if you set Z again for each tool. When one takes one, a program that cuts with none is named as it is in one file (`length-cancelled`): a warning, because our manual pages do not settle if the offset is still on after M30, and an error after a G49 for the same tool when Z is given again in G90. On LinuxCNC it is an error too for another tool, after a program that ends with `%` and no M30. At most 15 can go before, each with a file name of its own. A program that cuts before it gives A an angle is an error when the one before it did not end at A0 (`a-not-set`). The reasons are in [208-bar-cutoff-and-sequence.md](decisions/208-bar-cutoff-and-sequence.md).

**Not looked at:** a feed move that turns A (4 axes at once), the brake and the play of A, a bar that bends or runs out, a clamp that turns with the bar, and the time of the turns. A `--fixture` box stands still while the bar turns: it is checked against the tool, not against the bar. LinuxCNC, PathPilot, FANUC, Centroid, Haas, grblHAL, Mach3 and Mach4 are read; Grbl, Mazak, Okuma and SINUMERIK are refused with an A axis. How it works, with the measurements: [13-indexed-axis.md](decisions/13-indexed-axis.md).

## Limits

Each word that a control reads in another way, or that nothing in its block uses, is reported: a work offset or a tool number that the control does not have, a feed move with no F in G93, R beside I, J or K (a warning when they give one arc within the rounding of the words, else an error, and always an error under a scaling), R, I, J or K on a straight move (also with G53, G28 or G30), an R arc with no end, axis words beside G5.1, G43.1 or G50.1, and a repeat count that is not whole. After a cycle with a repeat count of zero at another X or Y (or at the same number of another work offset), a move below the top of the stock or the fixtures that depends on where the tool then is, is an error, except on Haas, whose manual says that the tool goes there; `--travel` checks that X and Y as a place of the tool. The rules of each control, with their pages, are in [101-silent-words.md](decisions/101-silent-words.md).

On Haas a lead-in of G41 or G42 with G0 (`G41 D1 G0 X10.`, or a G0 still in force) is an error (`cutter-comp`): use G1. One Haas manual takes G0 or G1 there and another names G1 only, so a pass would be a guess ([the decision](decisions/108-haas-g0-lead-in.md)). The same holds for the first move after G40, the lead-out ([why](decisions/235-haas-g0-lead-out.md)).

3 axes with a vertical tool only, and a bar that [A turns between the cuts](#a-bar-in-an-a-axis-indexed) (no undercut, T-slot or side cutter); cutter compensation (G41/G42) is applied in G17 only and not on Grbl, grblHAL, Mazak or Okuma, with the radius of tool `D` of `--tools`, a straight lead-in and lead-out and one move of lookahead, and each case that is not followed is an error (`cutter-comp`) after which the path is simulated as programmed (the list is in the [README](../README.md#what-the-converter-does-not-do-not-bugs)); G10, G52, G92, the uses of G68, G51, G51.1, G101 and G16 that the section above does not name, calls to a program in another file, macro statements, probing moves and any other G code that gcode-sim does not interpret are not applied, and each is an error where it appears, so the run cannot pass; on FANUC, Haas, Mazak and Okuma a length without a decimal point is an error, because the control may read `Z-5` as 0.005 mm; a G28, G30 or G53 move of X or Y with Z below the stock top is an error; all work offsets are taken as one zero; the shank and the holder are checked only for a tool whose `--tools` line gives them, and fixtures only as the boxes given; machine travel is checked only with `--travel`. A STEP model read with `--features step` is meshed to within a tenth of `--tol` of its curved faces, so a round wall reads right at the tolerance; the number of mesh steps each way is limited on a freeform, cone, sphere or torus face, so a very large one can be further off. An STL model is compared as it is: export it with a chord error well below `--tol`, because coarse facets show as a false deviation on round walls and can hide a real one.
