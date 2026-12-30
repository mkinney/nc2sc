# Changelog

What a user can do with each version of nc2sc. The part of a version is also the text of its [release](https://github.com/mkinney/nc2sc/releases).

## Not released yet

- `gcode-sim`: a bar in an A axis along X, indexed: a program that turns A with G0 and then cuts at that angle is simulated with `--bar`. It finds a turn with the tool too low, and a tool, holder or spindle nose that goes into the bar, the chuck or the tailstock, and compares the part with a model. You say which way A turns, except on Haas. On the command line only; the web page and the plugin refuse the A word ([how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#a-bar-in-an-a-axis-indexed), [#13](https://github.com/mkinney/nc2sc/issues/13)).
- `gcode-sim`: IF, WHILE and GOTO are followed on FANUC and Haas, so a program that steps down in a loop can be checked. Before, each was an error. Only the lines that the run comes to are checked, and the report says so. A loop with no end is stopped with an error ([#202](https://github.com/mkinney/nc2sc/issues/202), [how it is read](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#if-while-and-goto)).
- `gcode-sim`: functions in macro formulas, such as SIN, SQRT, ATAN and FIX, are worked out on FANUC and Haas. Before, each was an error. Each line with FIX or FUP of a whole number has a warning, because a control may have a little less or more there and give another number ([#205](https://github.com/mkinney/nc2sc/issues/205), [#229](https://github.com/mkinney/nc2sc/issues/229), [how they are read](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#functions)).
- `gcode-sim`: on FANUC a comment with no closing bracket is an error also in a line that is not run, such as one that a GOTO goes past or one below the end. With `--bar`, a program may turn A at most a million times, so an endless loop of turns takes less memory ([#211](https://github.com/mkinney/nc2sc/issues/211)).
- `gcode-sim`: a macro call with values (`G65 P9100 X1.5 Z-2.`) is run on FANUC, Haas and Centroid when the macro is in the same program. Before, each G65 was an error ([#10](https://github.com/mkinney/nc2sc/issues/10), [how it is read](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#macro-calls-with-g65)).
- `gcode-sim` with `--bar`: a turn of A at a height that the program does not give (after `G53`, `G28`, `G30`, a tool change or a missing `G43`) no longer passes with no message. With `--travel`, `--work-offset` and `--tool-length` a turn at a `G53` position is judged as any other; else it is the warning `a-turn-not-judged`, and the last line says `PASS, BUT the room at 2 of 5 turns of A was not judged` ([#207](https://github.com/mkinney/nc2sc/issues/207)).
- `gcode-sim` with `--bar`: the brief output has a line for each angle of the comparison; a part that passes with A turning the other way too gets the note `a-direction-not-proven`; and feed moves, arcs and cycles that turn A are one error with a count, not up to three for each line ([#208](https://github.com/mkinney/nc2sc/issues/208)).
- The web page shows at the top, in three pictures, what it does. The long text under the drill angles is in a fold.
- `gcode-sim` with `--bar`: `--cut-off X` says where you saw the part off the bar, and what is past it is not compared with the model. `--before rough.nc` runs another program on the bar first, so a program that cuts what others left can be checked; an error in any of them fails the run, and a program that cuts with no G43 beside one that has it is named ([#208](https://github.com/mkinney/nc2sc/issues/208), [how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#several-programs-on-one-bar)).
- `gcode-sim`: a chamfer tool with a flat tip can be given in the tools list, with `tip=` ([#208](https://github.com/mkinney/nc2sc/issues/208)).
- `gcode-sim` and the web page: when there are more feed plunges than a report lists, it lists the deepest ones, not the first. The brief output has one line for each tool, with the count and the deepest ([#208](https://github.com/mkinney/nc2sc/issues/208)).
- `gcode-sim`: a call that starts with `/` and sets a variable (`/M98 P50`) passed at the value of one position of the block delete switch. A use of that variable after the call, in a line without `/`, is now an error, until the program sets it again ([#160](https://github.com/mkinney/nc2sc/issues/160)). In the other lines and calls with `/` it is known, so optional depth passes (`/M98 P50` three times) pass. `/#100=-5.`, an error before, is read under the same rule ([#195](https://github.com/mkinney/nc2sc/issues/195)).
- `gcode-sim`, the web page and the plugin: a cut at a height that the tool length offset may not give no longer passes with no message: with no G43 since another tool was loaded (an error on LinuxCNC), with a tool that took no offset in a program that takes one later, after a G43 with no H or with H0 where our manual pages do not say what it takes, and on FANUC after G28, G30 or G53 moved Z, also when another tool was loaded in between. Each tool that cuts so gets its own message ([#154](https://github.com/mkinney/nc2sc/issues/154), [#216](https://github.com/mkinney/nc2sc/issues/216), [the rule](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/154-length-offset-unsure.md)).
- `gcode-sim`: a negative S is named also when nothing is cut with it: an error on LinuxCNC, PathPilot and Haas, a warning on the others ([#160](https://github.com/mkinney/nc2sc/issues/160)).
- `gcode-sim`: right programs that were refused are read now: the Haas variables #800 to #999 and #10000 to #10999 (without #10550 to #10599), a comment before `#100=2.`, and on FANUC, Haas and Centroid a variable that is set on the line of an O number (`O50 #1=-2.`). Where no manual page says that the control reads such a line, the report has a warning ([#160](https://github.com/mkinney/nc2sc/issues/160)).
- `gcode-sim`, the web page and the plugin: words after a `;` in a line (`G0 X1. ; G0 X2.`, `G1 X5. ; GOTO 10`) were left out with no message, and the program could pass. They are an error on FANUC and Haas now, where a `;` starts no comment, and a warning on Mach3, Mach4, Mazak and Grbl, and in `sheet-sim` for a laser and a waterjet. On FANUC a comment with no closing bracket is an error too, because it goes on over the next lines ([#204](https://github.com/mkinney/nc2sc/issues/204), [the rule](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/204-second-block.md)).
- `sheet-sim`: a right contour with a flat lead-in passes now, with a note. It is still refused when the lead-in has a corner and then a flat, straight piece, when the contour has a corner within eight kerfs of its start or a small bend on a side that meets there, when a side has a step or a chamfer of up to five kerfs, or when it does not close exactly ([the rule](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/156-flat-lead-in.md)); use a steeper one ([#156](https://github.com/mkinney/nc2sc/issues/156)).
- `sheet-sim`: program text after M2 or M30 is an error in plasma and waterjet programs too. On plasma a subprogram there that nothing calls is a warning ([#156](https://github.com/mkinney/nc2sc/issues/156)).
- `sheet-sim`: M212 or M213 with the torch on passed with no message on `tormach-plasma`. It is the warning `stop-with-torch-on` now, as for M1, because both codes pause the program on a machine with no Hypertherm adapter ([#27](https://github.com/mkinney/nc2sc/issues/27)).
- `sheet-sim`: the new option `--may-stay <x>,<y>` says that the scrap at this place, in a notch of a part, may stay on the sheet. Then it is a warning. Without the option it is the error `not-closed`, as before, because it can be a piece that you want. The text now says what is left behind and where, and gives the option for it ([#155](https://github.com/mkinney/nc2sc/issues/155), [#182](https://github.com/mkinney/nc2sc/issues/182)).
- `sheet-sim`: a piece in a notch that is missed at the mouth is named also when one single cut goes round the piece and the part. It is the warning `open-cut`, with its place, and the program passes: a right part with an open notch can have the same path. Before, that passed with no message, in 0.2.0 too. A gap within `--tabs` is a tab there, with a note ([#186](https://github.com/mkinney/nc2sc/issues/186)). The same when the notch is cut first and the mouth in line with the top of the part ([#188](https://github.com/mkinney/nc2sc/issues/188)), also when that cut goes round a larger part too ([#190](https://github.com/mkinney/nc2sc/issues/190)), and when the lead-out or the link to the next part crosses the lead-in over the mouth ([#220](https://github.com/mkinney/nc2sc/issues/220)).
- `sheet-sim`: an outline with a forgotten side, and a missed part in a chain whose gap is wide for it, are named with the warning `open-cut`. Before, they could pass with no message ([#155](https://github.com/mkinney/nc2sc/issues/155)).
- `gcode-sim --rebuild`: a cut in the last, partial cell at a side of the stock is named, also when it does not reach the side ([#155](https://github.com/mkinney/nc2sc/issues/155)).
- Only for a `gcode-sim` that you build with the STEP reader: a STEP file from SolidCraft with blind drilled holes is read now. Before, it could be refused with "a boundary point is not on its surface" ([#140](https://github.com/mkinney/nc2sc/issues/140)).
- `gcode-sim` needs less memory for a program of more than 250,000 moves: it keeps at most 250,000 of them (about 26 MB), where 4,000,000 took more than 400 MB. The report is the same. Such a program takes longer: about 1 second more for each 500,000 moves on our computer. Not with `--rebuild` or `--bar` ([#19](https://github.com/mkinney/nc2sc/issues/19), [#221](https://github.com/mkinney/nc2sc/issues/221)).
- The web page and the plugin take programs of up to 1,000,000 moves. Before, a program was cut short after 250,000, with an error. The other limits are the same, 16 MiB of text among them ([#221](https://github.com/mkinney/nc2sc/issues/221)).
- `gcode-sim`, the web page and the plugin: on Haas a G0 as the lead-in move of G41 or G42 is an error now, where it was a warning and the program could pass. Use G1. The Haas manuals do not agree that the control takes G0 there ([#108](https://github.com/mkinney/nc2sc/issues/108), [why](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/108-haas-g0-lead-in.md)).
- `gcode-sim`, the web page and the plugin: on FANUC, Haas and Centroid, a program that ends a scaling (`G50`), moves X and Y and then uses Z in G91 (`G91 G28 Z0.`, `G91 G1 Z-1.`) passed with only a warning, though it is not known from which Z the control goes on. It is an error now, and so are X and Y, an arc and a cycle in the same place. The message gives the repair: a move in G90 that gives the axis. A program that has that move passes as before ([#117](https://github.com/mkinney/nc2sc/issues/117), [the rule](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/117-axis-open-after-scaling.md)).

## 0.2.0

**Please update: 0.1.0 can pass a program that crashes**

`gcode-sim` 0.1.0 and the plugin 0.1.0 give no error for the eight kinds of wrong program below on many controls, and in most cases no message at all. The web page did the same; it always has the newest version. If you checked a program with 0.1.0, check it again.

1. A drilling cycle that starts below its R level: on FANUC and Haas the tool goes to the hole at rapid before it goes up, through the part ([#166](https://github.com/mkinney/nc2sc/issues/166)).
2. `G53 Z0` in G91: the tool may not go up to machine zero, and the next rapid goes through the part ([#167](https://github.com/mkinney/nc2sc/issues/167)).
3. A rapid in two axes: on many machines it is not a straight line, so the tool can hit the part or a clamp beside that line ([#168](https://github.com/mkinney/nc2sc/issues/168)).
4. A cut before the program gives the tool a Z, such as right after a tool change: 0.1.0 left the cut out, and the machine makes it at the height where the tool is ([#169](https://github.com/mkinney/nc2sc/issues/169)).
5. An M code that jumps or moves something, such as M96 on Haas, and words that nothing in their line uses: 0.1.0 passed over them ([#170](https://github.com/mkinney/nc2sc/issues/170)).
6. A program that does not give G90 or G17: the control takes the mode that is in force, which can be another one ([#171](https://github.com/mkinney/nc2sc/issues/171)).
7. An arc whose start and end are not at the same distance from its centre, on FANUC, Haas and Centroid: the control may stop, or cut another curve ([#172](https://github.com/mkinney/nc2sc/issues/172)).
8. Text that a control can read in another way: `X1E1`, a comment with no closing bracket, a Ctrl-Z, or a program with no M2 or M30 ([#173](https://github.com/mkinney/nc2sc/issues/173)).

Now each of them is an error or a warning; which one, and on which control, is under "What is found now". No simulator replaces the control's own graphics and an air cut.

**A right program can now get an error:** nc2sc does not know an M code that the builder of your machine added. On FANUC that is most M codes, such as M10 or M48. Look the code up in the manual of your machine:

- It moves nothing, does not jump or call a program, and changes nothing for what comes after it, such as a code for a chip conveyor: check a copy of the program without that code. The result is then for the copy. Do not change the program for the machine.
- Any other code, or you are not sure: nc2sc cannot check what comes after it, and a copy without the code does not help. A mirror image, for example, moves nothing itself, but the cuts after it are on the other side: the copy can pass, and the machine cuts something else. The same is true for a code that changes an offset or the spindle.

Thanks for the independent audit that found these.

**Which program a line is for**

Each line is for `gcode-sim`, the [web page](https://labs.craftydevs.org/nc2sc/) and the SolidCraft plugin, unless it names one of them. `sheet-sim` is a program of its own for cutting programs. It is not in the downloads, the web page or the plugin: you build it with Rust ([how](https://github.com/mkinney/nc2sc/blob/main/docs/sheet.md)).

**What is new**

- `sheet-sim` reads laser programs (Grbl 1.1 in laser mode) and waterjet programs. For waterjet you give the M codes of your water and abrasive valves.
- `sheet-sim` reads wire EDM programs in two axes, with an upright wire, for Sodick Mark 21, Mark 25, LN1W and LN2W. It shows the slugs and the parts, and checks the offsets, the start holes and the order of the passes.
- Macro variables with `+ - * /` and brackets are run (`#1=[#2+1.5]`, `G1 X#1`) on LinuxCNC, PathPilot, FANUC, Haas and Centroid. Before, each such line was an error.
- The plugin and the web page: the design of a long program now opens in SolidCraft 0.68 and later too. If it is very long, the design shows a coarser part and fewer points of the path, and the report says so. The checks still use every move.
- `gcode-sim --rebuild` stops with a message when a program needs too much time or memory, and it warns about a cut at the edge of the stock that it does not compare.

**What is found now and was missed before**

The eight kinds of the first part:

- A drilling cycle that starts below its R: an error when the tool goes through the stock on its way, on FANUC, Haas, Centroid, Mach4 and grblHAL. On the last three no manual page gives the order of the moves, so there is a warning too, also when the way is free ([#166](https://github.com/mkinney/nc2sc/issues/166)).
- G53 with an axis word in G91: an error; on Grbl and grblHAL a warning ([#167](https://github.com/mkinney/nc2sc/issues/167)).
- A rapid in two or three axes that is clear in a straight line, but not when each axis runs at its own rate: an error on FANUC and Haas, where a setting decides, and a warning where no manual page says it. No message on LinuxCNC, PathPilot and Mach3, where the line is straight. It is looked at against the stock and the shank and holder that you describe; clamps only in `gcode-sim` ([#168](https://github.com/mkinney/nc2sc/issues/168)).
- A feed move in X or Y at a Z that is not known: an error. G53 to a machine Z other than zero: a warning ([#169](https://github.com/mkinney/nc2sc/issues/169)).
- M codes that jump, that move something, or that no manual page names: an error on LinuxCNC, PathPilot, FANUC, Haas, Centroid, Mach3 and Mach4 (on the other controls they were one before). Those that switch an output: a warning. P, Q, D, E or H words that nothing uses: a warning in most cases ([#170](https://github.com/mkinney/nc2sc/issues/170)).
- No G90 or G91 before the first move, or no G17, G18 or G19 before the first arc or cycle: a warning (on Mazak and Okuma an error, as before) ([#171](https://github.com/mkinney/nc2sc/issues/171)).
- An arc whose start and end are not at the same distance from its centre, on FANUC, Haas and Centroid: an error above 0.5 mm, and a warning above both 0.005 mm and 0.1 % of the radius ([#172](https://github.com/mkinney/nc2sc/issues/172)).
- `X1E1` and a comment with no closing bracket: an error on the controls that refuse them, else a warning. Program text after a Ctrl-Z, and no M2 or M30: a warning ([#173](https://github.com/mkinney/nc2sc/issues/173)).

And also:

- A cut with no F, with F0, or with no new F after the feed mode changed: an error on LinuxCNC, PathPilot and FANUC in most of these cases, else a warning.
- A cut after the tool length offset is cancelled (G49, or H0 where the facts of the control say that it cancels): an error when the program gave a new Z since then, else a warning.
- A length offset with another number than the tool (`T1` with `G43 H2`): a note.
- One P that two codes of a line can take, such as a work offset and an output: an error, or a warning when no cut depends on it.
- An H or a P of G30 that is not a whole number, a number of turns that is not one (on LinuxCNC and PathPilot), and an R beside G4 that nothing uses: an error.
- Drilling cycles in G91: on LinuxCNC and PathPilot, R is now counted from where the tool is, so a tool that goes down into the stock from hole to hole is seen. On Haas and grblHAL it is a warning where R can be read in two ways.
- `gcode-sim --travel`: the side shift of a fine boring cycle (G76) can go past the travel.
- `sheet-sim`: an outline that stops short of its start is an error also when its leads hide the gap; before, that was a warning. A cut through the middle of a part is a warning.

**Runs, files and limits**

- `gcode-sim` takes one program at a time. Before, of two programs only the last was checked, with no message ([#174](https://github.com/mkinney/nc2sc/issues/174)). It also refuses a wrong word after `--format` and a number such as `nan` ([#176](https://github.com/mkinney/nc2sc/issues/176)).
- `gcode-sim` and `sheet-sim` remove the files of an earlier run when a new run of the same program starts, so a run that fails leaves no old report. An output never replaces an input file ([#175](https://github.com/mkinney/nc2sc/issues/175)).
- `sheet-sim` writes `<name>.sheet.solidcraft.json`. Before, it was `<name>.solidcraft.json`, the name that `gcode-sim --rebuild` uses.
- `gcode-sim` and `sheet-sim` print control characters of a program or a file name as text.
- `gcode-sim ... | head` ends with no panic ([#176](https://github.com/mkinney/nc2sc/issues/176)).
- `gcode-sim`, the web page and the plugin: a cut that would take hours, and a program with more than 1,000,000 errors, end with an error that says so.
- The plugin: Cancel works during the cut too.

**What is refused on purpose**

A program with one of these can be right on your machine. It gets an error because nc2sc cannot be sure.

- Macros with IF, WHILE, GOTO or G65, functions such as SQRT, system variables, and a variable that has no value yet. On every control but the five above, each variable.
- An M code that nc2sc does not know: what to do is at the top of this version.
- Two M codes on one line, such as `T1 M6 M3`, on Haas, Centroid and Mach4: their manuals allow one. Write them on two lines.
- `sheet-sim`, wire EDM: taper and four axes, a negative offset, and a length with no decimal point. Also a skim or the cut of a tab in a form that it does not know ([the list](https://github.com/mkinney/nc2sc/blob/main/docs/wire.md#skims-and-tabs)).
- `sheet-sim`: a right contour with a flat lead-in ([#156](https://github.com/mkinney/nc2sc/issues/156)); use a steeper one. A tab that you leave on purpose needs `--tabs`.

**Known gaps**

- A call with `/` that sets a variable is run as with the block delete switch off, with a warning. The values with the switch on are not checked ([#160](https://github.com/mkinney/nc2sc/issues/160)). In 0.1.0 such a program was an error, because variables were not read.
- Some cuts whose tool length offset is not known give no message, such as a second tool with no G43 after a first tool with one ([#154](https://github.com/mkinney/nc2sc/issues/154)).
- A rapid that is not straight is looked at with the same rate on each axis; a machine with other rates takes another way. The rapids of G28, G30 and G53 are looked at along the straight line only.
- Okuma and SINUMERIK: a program with no M2 or M30 gives no message. On SINUMERIK a program with no G90 gives none either.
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
- Do the first of these in your browser, with nothing uploaded, on the [web page](https://labs.craftydevs.org/nc2sc/). It also saves a SolidCraft design with the part and the toolpath.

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
