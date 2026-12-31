# Changelog

What a user can do with each version of nc2sc. The part of a version is also the text of its [release](https://github.com/mkinney/nc2sc/releases).

## Not released yet

- `gcode-sim`, the web page and the plugin: on FANUC, Haas and Centroid, the rule of 0.3.1 for the end of a scaling now holds for the end of a rotation (`G69`) and of a mirror (`G50.1`, Haas `G100`), and for the start of a mirror or a scaling. When the next moves leave out an axis whose value the change made unsure, that axis in G91, an arc in a plane with it, a drilling cycle (for Z) and a `G68` or `G51` that takes its centre from it are errors until a move in G90 names the axis. An example for FANUC: `G50.1 X0.`, `G0 Y3.`, `G91 G1 X1.` passed with a warning. A program that gives each axis in its first G90 move passes as before ([#238](https://github.com/mkinney/nc2sc/issues/238), [the rule](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/238-axis-open-after-every-change.md)).
- On Haas, a G0 as the first move after `G40` (the lead-out) is an error that says to use G1, as for the lead-in. It gave no message before ([#235](https://github.com/mkinney/nc2sc/issues/235), [why](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/235-haas-g0-lead-out.md)).

## 0.3.1

**Please update if your programs use G51 (scaling) on FANUC, Haas or Centroid**

0.3.0 can pass a program that goes on after a scaling from a place that is not known. `gcode-sim` 0.3.0 and the plugin 0.3.0 give only a warning, on the first move after the `G50`, and no error. The web page did the same; it always has the newest version. If you checked such a program with 0.3.0, check it again.

An example for FANUC and Haas:

```gcode
G51 X0. Y0. Z0. P2.
G0 X1. Y1. Z5.
G50
G0 X2. Y3.
G91 G28 Z0.
```

At the `G50` the tool is at Z10, but the program wrote Z5. We found no source that says from which of the two the control goes on, and the move of X and Y does not settle it. So the last line may go to another place than the simulated one. It is an error now.

**Which programs get an error now:** those where a scaling moved an axis, `G50` ended it, the next moves leave that axis out, and then, before a G90 move names it, comes one of these:

- the axis in G91, such as `G91 G28 Z0.` or `G91 G1 Z-1.`;
- an arc in a plane with that axis;
- a drilling cycle, when the axis is Z;
- a `G51` or `G68` that gives no centre for that axis, such as `G51 X0. Y0. P2.` on Haas.

On Centroid this holds for a mirror too, because it is a `G51` with a negative I or J. A `G28` with no axis does not make the axis known.

**The repair is one line** before the line with the error: a G90 move that names the axis, with your own safe value, for example for Z:

```gcode
G90 G0 Z20.
```

If the lines after it need G91, write `G91` again. A program that already has such a move passes as before ([#117](https://github.com/mkinney/nc2sc/issues/117), [the rule](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/117-axis-open-after-scaling.md)).

**Controls**

As in 0.3.0. The fix is for FANUC, Haas and Centroid, the three on which G51 is simulated.

**What is checked**

As in 0.3.0, and the axis after a scaling, as above.

**What is not checked**

- As in 0.3.0 (the list is in its part of the [changelog](https://github.com/mkinney/nc2sc/blob/main/CHANGELOG.md#030)).
- The same gap after a rotation or a mirror ends (`G69`, `G50.1`, `G100` on Haas), and after a scaling starts, when the first move leaves an axis out: that is still only a warning. After these, name X, Y and Z in a G90 move ([#238](https://github.com/mkinney/nc2sc/issues/238)).

nc2sc is not a safety check. **A pass is not a safety certificate:** check every program with the control's own graphics and an air cut.

## 0.3.0

**Please update: 0.2.0 can pass these wrong programs**

`gcode-sim` 0.2.0 and the plugin 0.2.0 give no message for the kinds 1 to 3 below, and only a warning for 4 to 6. `sheet-sim` 0.2.0 gives no message for 7 to 12. The web page did the same; it always has the newest version. If you checked such a program with 0.2.0, check it again.

In `gcode-sim`, the plugin and the web page:

1. A cut at a height that the tool length offset may not give, such as a tool that cuts with no G43 of its own after a tool change. An error or a warning, by the control and the case ([all cases](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#feed-and-tool-length), [#154](https://github.com/mkinney/nc2sc/issues/154), [#216](https://github.com/mkinney/nc2sc/issues/216)).
2. Words after a `;`, such as `G1 Z-1. F100. ; GOTO 10` or `X5. ; G0 Z5.`: 0.2.0 left them out. On FANUC and Haas, where a `;` starts no comment, this is now an error. On Mach3, Mach4, Mazak and Grbl, where we found no manual page that says it does, it is now the warning `second-block`, and the program still passes ([#204](https://github.com/mkinney/nc2sc/issues/204), [why](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/204-second-block.md)).
3. An S below zero in a line that cuts nothing: an error on LinuxCNC, PathPilot and Haas, a warning on the others ([#160](https://github.com/mkinney/nc2sc/issues/160)).
4. A comment with no closing bracket on FANUC: the control skips the next lines up to a `)`, but 0.2.0 ran them, with a warning only. Now an error ([#204](https://github.com/mkinney/nc2sc/issues/204)).
5. A variable that a call with `/` sets (`/M98 P50`), used later in a line without `/`: with the block delete switch on, it has another value. 0.2.0 gave only the warning that each block with `/` gets. Now an error ([#160](https://github.com/mkinney/nc2sc/issues/160)).
6. On Haas, a lead-in move of G41 or G42 with G0: one Haas manual takes G0 there, another names G1 only. 0.2.0 gave a warning and passed. Now an error: use G1 ([#108](https://github.com/mkinney/nc2sc/issues/108), [why](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/108-haas-g0-lead-in.md)).

In `sheet-sim`, which you build yourself (it is not in the downloads, the web page or the plugin):

7. A stop in a plasma cut with the torch on (M0, M1, M6, M212 or M213 on `tormach-plasma`): no code turns the torch off, and the head stands in one place. Now a warning ([#156](https://github.com/mkinney/nc2sc/issues/156), [#27](https://github.com/mkinney/nc2sc/issues/27)).
8. Program text after M2 or M30 in a plasma or waterjet program: it is never cut. Now an error ([#156](https://github.com/mkinney/nc2sc/issues/156)).
9. A plasma move with no F in G93. Now an error ([#156](https://github.com/mkinney/nc2sc/issues/156)).
10. An outline with a forgotten side, and a missed part in a chain whose gap is wide for it. Now the warning `open-cut` ([#155](https://github.com/mkinney/nc2sc/issues/155)).
11. A piece in a notch that is missed at the mouth, when one cut goes round the piece and the part. Now the warning `open-cut`, with its place ([#186](https://github.com/mkinney/nc2sc/issues/186), [#188](https://github.com/mkinney/nc2sc/issues/188), [#190](https://github.com/mkinney/nc2sc/issues/190), [#220](https://github.com/mkinney/nc2sc/issues/220)).
12. Words after a `;` in a laser or waterjet program, such as `G1 X59.5 Y30 F300 ; G0 X9.`: they are not read. Now the warning `second-block` ([#204](https://github.com/mkinney/nc2sc/issues/204), [why](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/204-second-block.md)).

No simulator replaces the control's own graphics and an air cut.

**A right program can now get an error:** on FANUC and Haas a note after a `;` with a letter and a number, such as `; tool T8`, is read as words. Put the note in round brackets.

**Which program a line is for**

Each line is for `gcode-sim`, the [web page](https://labs.craftydevs.org/nc2sc/) and the SolidCraft plugin, unless it names one of them. `sheet-sim` is a program of its own for cutting programs. It is not in the downloads, the web page or the plugin: you build it with Rust ([how](https://github.com/mkinney/nc2sc/blob/main/docs/sheet.md)).

**What is new: macro programs on FANUC and Haas**

Before, each of the first three was an error.

- IF, WHILE and GOTO are followed, so a program that steps down in a loop can be checked. Only the lines that the run comes to are checked, and the report says so. A loop with no end is stopped with an error ([how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#if-while-and-goto), [#202](https://github.com/mkinney/nc2sc/issues/202)).
- Functions such as SIN, SQRT, ATAN and FIX are worked out. Each line with FIX or FUP of a whole number gets a warning, because the control can get another number there ([how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#functions), [#205](https://github.com/mkinney/nc2sc/issues/205), [#229](https://github.com/mkinney/nc2sc/issues/229)).
- A macro call with values (`G65 P9100 X1.5 Z-2.`) is run when the macro is in the same program, on Centroid too ([how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#macro-calls-with-g65), [#10](https://github.com/mkinney/nc2sc/issues/10)).
- A variable that a line with `/` sets is known in the other lines with `/`. So `/#100=-5.`, an error before, is read now, and optional passes (`/M98 P50` three times) pass as before ([#195](https://github.com/mkinney/nc2sc/issues/195)).
- Right programs that were refused are read: the Haas variables #800 to #999 and #10000 to #10999 (without #10550 to #10599), a comment before `#100=2.`, and on FANUC, Haas and Centroid `O50 #1=-2.`. Where no manual page says that the control reads such a line, it is a warning ([#160](https://github.com/mkinney/nc2sc/issues/160)).
- On FANUC a comment with no closing bracket is an error also in a line that is not run, such as one that a GOTO goes past or one below the end ([#211](https://github.com/mkinney/nc2sc/issues/211)).

**What is new: a bar in an A axis** (`gcode-sim --bar`, on the command line only; the web page and the plugin refuse the A word)

- `gcode-sim`: a program that turns A with G0 and then cuts at that angle is simulated. It finds a turn with the tool too low, and a tool, holder or spindle nose that goes into the bar, the chuck or the tailstock, and compares the part with a model. You say which way A turns, except on Haas ([how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#a-bar-in-an-a-axis-indexed), [#13](https://github.com/mkinney/nc2sc/issues/13)).
- A turn of A at a height that the program does not give (after G53, G28, G30, a tool change or a missing G43) is the warning `a-turn-not-judged`, and the last line says `PASS, BUT the room at 2 of 5 turns of A was not judged`. With `--travel`, `--work-offset` and `--tool-length`, a turn at a G53 position is judged ([#207](https://github.com/mkinney/nc2sc/issues/207)).
- `--cut-off X` says where you saw the part off the bar: what is past it is not compared with the model. `--before rough.nc` runs other programs on the bar first; an error in any of them fails the run ([how](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#several-programs-on-one-bar), [#208](https://github.com/mkinney/nc2sc/issues/208)).
- The brief output has a line for each angle. A part that passes with A turning the other way too gets the note `a-direction-not-proven`. Feed moves, arcs and cycles that turn A are one error with a count ([#208](https://github.com/mkinney/nc2sc/issues/208)).
- A program may turn A at most a million times, so an endless loop of turns takes less memory ([#211](https://github.com/mkinney/nc2sc/issues/211)).

**What is new: other checks and reports**

- A chamfer tool with a flat tip can be given in the tools list, with `tip=` ([#208](https://github.com/mkinney/nc2sc/issues/208)).
- When there are more feed plunges than the report lists (50 in `gcode-sim`, 20 on the web page and in the plugin), it lists the deepest, not the first. The brief output of `gcode-sim` has a line for each tool, with the count and the deepest ([#208](https://github.com/mkinney/nc2sc/issues/208)).
- The web page shows at the top, in three pictures, what it does. The long text under the drill angles is in a fold.
- `gcode-sim --rebuild`: a cut in the last, partial cell at a side of the stock is named, also when it does not reach the side ([#155](https://github.com/mkinney/nc2sc/issues/155)).
- Only for a `gcode-sim` that you build with the STEP reader: a STEP file from SolidCraft with blind drilled holes is read now. Before, it could be refused with "a boundary point is not on its surface" ([#140](https://github.com/mkinney/nc2sc/issues/140)).

**What is new: `sheet-sim`**

- A right contour with a flat lead-in passes now, with a note. Some are still refused ([the rules](https://github.com/mkinney/nc2sc/blob/main/docs/sheet.md), [why](https://github.com/mkinney/nc2sc/blob/main/docs/decisions/156-flat-lead-in.md)); use a steeper lead-in ([#156](https://github.com/mkinney/nc2sc/issues/156)).
- On plasma, a subprogram after the end that nothing calls is a warning ([#156](https://github.com/mkinney/nc2sc/issues/156)).
- `--may-stay <x>,<y>` says that the scrap at this place, in a notch of a part, may stay on the sheet: then it is a warning. Without it, it is the error `not-closed`, as before, because it can be a piece that you want. The text says what is left behind and where ([#155](https://github.com/mkinney/nc2sc/issues/155), [#182](https://github.com/mkinney/nc2sc/issues/182)).
- A gap within `--tabs` in such a notch is a tab, with a note ([#186](https://github.com/mkinney/nc2sc/issues/186)).

**What is new: long programs and the plugin**

- `gcode-sim` needs less memory for a program of more than 250,000 moves: it keeps at most 250,000 of them (about 26 MB), where 4,000,000 took more than 400 MB. The report is the same. Such a program takes longer: about 1 second more for each 500,000 moves on our computer. Not with `--rebuild` or `--bar` ([#19](https://github.com/mkinney/nc2sc/issues/19), [#221](https://github.com/mkinney/nc2sc/issues/221)).
- The web page and the plugin take programs of up to 1,000,000 moves. Before, a program was cut short after 250,000, with an error. The other limits are the same, 16 MiB of text among them ([#221](https://github.com/mkinney/nc2sc/issues/221)).
- The plugin needs SolidCraft 0.77.0 or later, the newest stable release when 0.3.0 was made, and is tested with it. With an older SolidCraft, update SolidCraft first ([#233](https://github.com/mkinney/nc2sc/issues/233)).

**What is refused on purpose**

A program with one of these can be right on your machine. It gets an error because nc2sc cannot be sure.

- Macros: IF, WHILE, GOTO and functions on every control but FANUC and Haas; G65 on every control but these two and Centroid; system variables, and a variable that has no value yet; on Grbl, grblHAL, Mach3, Mach4 and Mazak each variable ([the full list](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#macro-variables)).
- An M code that nc2sc does not know: what to do is at the top of [0.2.0](https://github.com/mkinney/nc2sc/blob/main/CHANGELOG.md#020).
- Two M codes on one line, such as `T1 M6 M3`, on Haas, Centroid and Mach4: their manuals allow one. Write them on two lines.
- `gcode-sim --bar`: a feed move, arc or cycle that turns A; and Grbl, Mazak, Okuma and SINUMERIK.
- `sheet-sim`, wire EDM: taper and four axes, a negative offset, and a length with no decimal point. Also a skim or the cut of a tab in a form that it does not know ([the list](https://github.com/mkinney/nc2sc/blob/main/docs/wire.md#skims-and-tabs)).
- `sheet-sim`: some right contours with a flat lead-in (above). A tab that you leave on purpose needs `--tabs`, and scrap that may stay in a notch needs `--may-stay`.

**Known gaps**

- A call with `/` is checked for the variables it sets. What else it changes with the switch on (the position, G91, the tool, a feed) is not; the warning for blocks with `/` stands for it ([#160](https://github.com/mkinney/nc2sc/issues/160)).
- With IF, WHILE and GOTO one way through the program is checked: that of the values that the program sets ([#202](https://github.com/mkinney/nc2sc/issues/202)).
- On FANUC and Haas a note after a `;` with no number in it is only a warning, and the control may stop there. On Mach3, Mach4, Mazak and Grbl, and in `sheet-sim` for a laser and a waterjet, a move lost after a `;` is only a warning ([#204](https://github.com/mkinney/nc2sc/issues/204)).
- A rapid that is not straight is looked at with the same rate on each axis; a machine with other rates takes another way. The rapids of G28, G30 and G53 are looked at along the straight line only.
- Okuma and SINUMERIK: a program with no M2 or M30 gives no message. On SINUMERIK a program with no G90 gives none either. On LinuxCNC, PathPilot, FANUC, Haas and Centroid, a program that ends with `%` and has no M2 or M30 gives no message.
- On Haas a lead-out with G0 (`G40 G0 X...`) gives no message. The lead-in with G0 is an error now (kind 6); the newer Haas manual asks for G01 at the lead-out too ([#235](https://github.com/mkinney/nc2sc/issues/235)). Use G1 for both.
- After a scaling, a rotation or a mirror ends, an axis that the next move leaves out can stand in another place than we think, and there is only a warning ([#117](https://github.com/mkinney/nc2sc/issues/117), [#238](https://github.com/mkinney/nc2sc/issues/238)).
- `gcode-sim --bar`: what it does not look at is in [the docs](https://github.com/mkinney/nc2sc/blob/main/docs/usage.md#several-programs-on-one-bar) ("Not looked at").
- `sheet-sim`: four kinds of missed piece in a notch have no message ([which](https://github.com/mkinney/nc2sc/blob/main/docs/sheet.md)). Wire EDM: what the first step leaves out, and what only a note says when the CAM moved the path ([#149](https://github.com/mkinney/nc2sc/issues/149)).

A wrong program can still pass. The other problems that we know of are in the [open problems](https://github.com/mkinney/nc2sc/issues?q=is%3Aissue+is%3Aopen+label%3Abug).

**Controls**

As in 0.2.0: LinuxCNC, Tormach PathPilot, FANUC, Haas, Centroid CNC12, Mach3, Mach4, Grbl 1.1, grblHAL, Mazak (EIA/ISO programs), Okuma OSP (machining centers, no fixed cycles yet) and Siemens SINUMERIK 828D (a first part of its language). With `--bar`: LinuxCNC, PathPilot, FANUC, Centroid, Haas, grblHAL, Mach3 and Mach4. A program for another control may give errors or be read wrongly.

**What is checked**

- Rapid moves that cut stock, cuts with the spindle stopped, steep plunges, cuts whose tool length offset is not sure, and what is listed above and in 0.2.0.
- Codes that the simulation does not follow: an error, so that the program cannot pass. The plugin and the web page also report codes that the control's facts do not name; for `gcode-sim` give `--facts data/ncfacts`.
- Units, numbers without a decimal point, arcs, cutter compensation in the XY plane (on LinuxCNC, PathPilot, FANUC, Haas and Centroid), and taps and thread mills against their hole and pitch.
- Only when you describe them: the shank and the holder. Only in `gcode-sim`: fixtures, the travel of the machine, the comparison with your model, and with `--bar` the bar, the chuck, the tailstock and the spindle nose.

**What is not checked**

- The size of a feed or a speed, the spindle head, and the holder, fixtures or travel when you did not describe them.
- The values in the control itself: tool lengths, work offsets and cutter compensation. The simulation takes your tool list, and all work offsets as one zero.
- No lathe, no 5th axis, no cut while A turns, no undercuts, no probing. A 4th axis only as a bar that A turns between the cuts, in `gcode-sim`.

The [full list](https://github.com/mkinney/nc2sc#what-the-converter-does-not-do-not-bugs) is in the README. nc2sc is not a safety check. **A pass is not a safety certificate:** check every program with the control's own graphics and an air cut.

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
