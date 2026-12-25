# Changelog

What a user can do with each version of nc2sc. The part of a version is also the text of its [release](https://github.com/mkinney/nc2sc/releases).

## Not released yet

For `gcode-sim`, the web page and the plugin, unless a line names one of them or `sheet-sim`.

**What is found now and was missed before**

These programs passed with no message in 0.1.0 and 0.2.0. If you checked a program with one of them, check it again.

- A drilling cycle that starts below its R on FANUC and Haas: the tool goes through the part at rapid before it goes up. An error; on Centroid, Mach4 and grblHAL also a warning ([#166](https://github.com/mkinney/nc2sc/issues/166)).
- `G53 Z0` in G91: an error, because it may not go to the machine position ([#167](https://github.com/mkinney/nc2sc/issues/167)).
- A rapid in two axes that hits the stock or a clamp when the machine does not go in a straight line: an error on Haas and FANUC, where a setting decides, and a warning where no manual page says it ([#168](https://github.com/mkinney/nc2sc/issues/168)).
- A feed move in X or Y before the program gives the tool a Z: an error. G53 to a machine height other than zero: a warning ([#169](https://github.com/mkinney/nc2sc/issues/169)).
- M codes that jump, that move something, or that no manual page names: an error. Those that switch an output, and P, Q, D, E or H words that nothing uses: a warning in most cases ([#170](https://github.com/mkinney/nc2sc/issues/170)).
- A program that does not give G90 or G17: a warning ([#171](https://github.com/mkinney/nc2sc/issues/171)).
- An arc whose start and end are not at the same distance from its centre, on FANUC, Haas and Centroid: a warning, and an error above 0.5 mm ([#172](https://github.com/mkinney/nc2sc/issues/172)).
- `X1E1`, a comment with no closing bracket, a Ctrl-Z in the file, and a program with no M2 or M30: an error or a warning ([#173](https://github.com/mkinney/nc2sc/issues/173)).

A right program can get one of these errors: an M code that the builder of your machine added is not known to nc2sc.

**Runs, files and limits**

- `gcode-sim` takes one program at a time. Before, of two programs only the last was checked, with no message ([#174](https://github.com/mkinney/nc2sc/issues/174)). A wrong word after `--format`, and a number such as `nan`, are refused.
- The files of an earlier run are removed when a new run of the same program starts, so a run that fails leaves no old report. An output never replaces an input file ([#175](https://github.com/mkinney/nc2sc/issues/175)).
- `sheet-sim` writes `<name>.sheet.solidcraft.json`. Before, it was `<name>.solidcraft.json`, the name that `gcode-sim --rebuild` uses.
- Control characters of a program or a file name are printed as text.
- `gcode-sim ... | head` ends with no panic ([#176](https://github.com/mkinney/nc2sc/issues/176)).
- A cut that would take hours, and a program with more than 1,000,000 errors, end with an error that says so. In the plugin and the web page, Cancel works during the cut.

## 0.2.0

Each line is for `gcode-sim`, the [web page](https://mkinney.github.io/nc2sc/) and the SolidCraft plugin, unless it names one of them. `sheet-sim` is a program of its own for cutting programs. It is not in the downloads, the web page or the plugin: you build it with Rust ([how](https://github.com/mkinney/nc2sc/blob/main/docs/sheet.md)).

**What is new**

- `sheet-sim` reads laser programs (Grbl 1.1 in laser mode) and waterjet programs. For waterjet you give the M codes of your water and abrasive valves.
- `sheet-sim` reads wire EDM programs in two axes, with an upright wire, for Sodick Mark 21, Mark 25, LN1W and LN2W. It shows the slugs and the parts, and checks the offsets, the start holes and the order of the passes.
- Macro variables with `+ - * /` and brackets are run (`#1=[#2+1.5]`, `G1 X#1`) on LinuxCNC, PathPilot, FANUC, Haas and Centroid. Before, each such line was an error.
- The plugin and the web page: the design of a long program now opens in SolidCraft 0.68 and later too. If it is very long, the design shows a coarser part and fewer points of the path, and the report says so. The checks still use every move.
- `gcode-sim --rebuild` stops with a message when a program needs too much time or memory, and it warns about a cut at the edge of the stock that it does not compare.

**What is found now and was missed before**

- A cut with no F, with F0, or with no new F after the feed mode changed: an error on LinuxCNC, PathPilot and FANUC in most of these cases, else a warning.
- A cut after the tool length offset is cancelled (G49 or H0): an error when the program gave a new Z since then, else a warning.
- A length offset with another number than the tool (`T1` with `G43 H2`): a note.
- One P that two codes of a line can take, such as a work offset and an output: an error, or a warning when no cut depends on it.
- An H, a P of G30 or a number of turns that is not a whole number, and an R beside G4 that nothing uses: an error.
- Drilling cycles in G91: on LinuxCNC and PathPilot, R is now counted from where the tool is, so a tool that goes down into the stock from hole to hole is seen. On Haas and grblHAL it is a warning where R can be read in two ways.
- `gcode-sim --travel`: the side shift of a fine boring cycle (G76) can go past the travel.
- `sheet-sim`: an outline that stops short of its start is an error, also with a lead-out after it. A cut through the middle of a part is a warning.

**What is refused on purpose**

A program with one of these can be right on your machine. It gets an error because nc2sc cannot be sure.

- Macros with IF, WHILE, GOTO or G65, functions such as SQRT, system variables, and a variable that has no value yet. On every control but the five above, each variable.
- Two M codes on one line, such as `T1 M6 M3`, on Haas, Centroid and Mach4: their manuals allow one. Write them on two lines.
- `sheet-sim`, wire EDM: taper and four axes, a negative offset, and a length with no decimal point. Also a skim or the cut of a tab in a form that it does not know ([the list](https://github.com/mkinney/nc2sc/blob/main/docs/wire.md#skims-and-tabs)).
- `sheet-sim`: a right contour with a flat lead-in ([#156](https://github.com/mkinney/nc2sc/issues/156)); use a steeper one. A tab that you leave on purpose needs `--tabs`.

**Known gaps**

- A call with `/` that sets a variable is run as with the block delete switch off, with a warning. The values with the switch on are not checked ([#160](https://github.com/mkinney/nc2sc/issues/160)). In 0.1.0 such a program was an error, because variables were not read.
- Some cuts whose tool length offset is not known give no message, such as a second tool with no G43 after a first tool with one ([#154](https://github.com/mkinney/nc2sc/issues/154)).
- After a scaling of Z ends, the height of the next moves can be unsure, and there is only a warning ([#117](https://github.com/mkinney/nc2sc/issues/117)).
- `sheet-sim`, wire EDM: what the first step leaves out, and what only a note says when the CAM moved the path ([#149](https://github.com/mkinney/nc2sc/issues/149)).
- `sheet-sim`: an outline with a forgotten side can pass with no message ([#155](https://github.com/mkinney/nc2sc/issues/155)). So can program text after M2 or M30 in a plasma or waterjet program ([#156](https://github.com/mkinney/nc2sc/issues/156)).
- Only for a `gcode-sim` that you build with the STEP reader: a STEP file from SolidCraft with drilled holes can be refused ([#140](https://github.com/mkinney/nc2sc/issues/140)). Use an STL file. The downloads read STL only.

A wrong program can still pass. The other problems that we know of are in the [open problems](https://github.com/mkinney/nc2sc/issues?q=is%3Aissue+is%3Aopen+label%3Abug).

**Controls**

As in 0.1.0: LinuxCNC, Tormach PathPilot, FANUC, Haas, Centroid CNC12, Mach3, Mach4, Grbl 1.1, grblHAL, Mazak (EIA/ISO programs), Okuma OSP (machining centers, no fixed cycles yet) and Siemens SINUMERIK 828D (a first part of its language). A program for another control may give errors or be read wrongly.

**What is checked**

- Rapid moves that cut stock, cuts with the spindle stopped, steep plunges, and what is listed above.
- Codes that the simulation does not follow: an error, so that the program cannot pass. The plugin and the web page also report codes that the control's facts do not name; for `gcode-sim` give `--facts data/ncfacts`.
- Units, numbers without a decimal point, arcs, cutter compensation in the XY plane (on LinuxCNC, PathPilot, FANUC, Haas and Centroid), and taps and thread mills against their hole and pitch.
- Only when you describe them: the shank and the holder. Only in `gcode-sim`: fixtures, the travel of the machine, and the comparison with your model.

**What is not checked**

- The size of a feed or a speed, the spindle head, and the holder, fixtures or travel when you did not describe them.
- The values in the control itself: tool lengths, work offsets and cutter compensation. The simulation takes your tool list, and all work offsets as one zero.
- No lathe, no 4th or 5th axis, no undercuts, no probing.

The [full list](https://github.com/mkinney/nc2sc#what-the-converter-does-not-do-not-bugs) is in the README. nc2sc is not a safety check. **A pass is not a safety certificate:** check every program with the control's own graphics and an air cut.

## 0.1.0

The first numbered version.

**What you can do**

- See what a posted 3-axis milling program cuts: `gcode-sim` removes the material from a stock block with the program's tools and writes the part as STL and 3MF, which SolidCraft imports.
- Compare the part with your model (STL): the worst over-cut, the worst material left, the program lines that cause them, pass or fail at your tolerance, and a colour map.
- Get an editable SolidCraft model of a 2.5D part from its program (`--rebuild`): floors, walls, bores and drilled holes.
- See where a program spends its time (`--time`, and on the web page): cutting, air cutting, rapids, tool changes and dwells, and the longest stretches. It is an estimate, and it names what it assumes.
- Do the first of these in your browser, with nothing uploaded, on the [web page](https://mkinney.github.io/nc2sc/). It also saves a SolidCraft design with the part and the toolpath.

**Controls**

LinuxCNC, Tormach PathPilot, FANUC, Haas, Centroid CNC12, Mach3, Mach4, Grbl 1.1, grblHAL, Mazak (EIA/ISO programs), Okuma OSP (machining centers, no fixed cycles yet) and Siemens SINUMERIK 828D (a first part of its language). A program for another control may give errors or be read wrongly.

**What is checked**

- Rapid moves that cut stock, cuts with the spindle stopped, and steep plunges.
- Codes that the simulation does not follow: an error, so that the program cannot pass. With `--facts data/ncfacts`, codes that the control's facts do not name are reported too.
- Units, numbers without a decimal point where the control may read them in its smallest unit, and arcs whose radii do not agree.
- Cutter compensation in the XY plane, on LinuxCNC, PathPilot, FANUC, Haas and Centroid. On the other controls it is an error.
- Taps and thread mills against their hole and their pitch.
- Only when you describe them: the shank and the holder, fixtures (as boxes), and the travel of the machine.

These checks have gaps that we know of: a wrong program can still pass. They are in the [open problems](https://github.com/mkinney/nc2sc/issues?q=is%3Aissue+is%3Aopen+label%3Abug).

**What is not checked**

- Feeds and speeds, the spindle head, and the holder, fixtures or travel when you did not describe them.
- The values in the control itself: tool lengths, work offsets and cutter compensation. The simulation takes your tool list, and all work offsets as one zero.
- The bottom of the stock and its sides below the cut, in the comparison with a model.
- No lathe, no 4th or 5th axis, no undercuts, no macros or variables, no probing.

The [full list](https://github.com/mkinney/nc2sc#what-the-converter-does-not-do-not-bugs) is in the README. **A pass is not a safety certificate:** check every program with the control's own graphics and an air cut.
