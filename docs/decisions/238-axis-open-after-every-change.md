## #238 - An axis is open after each start or end of a rotation, mirror or scaling that changed its value

This file widens [117-axis-open-after-scaling.md](117-axis-open-after-scaling.md) and closes its "Left open". That file stays as it was written.

**Decided.** The rule of #117 holds after the end of a rotation (G69) and of a mirror (G50.1, Haas G100), and after the start of a mirror or a scaling, on FANUC, Haas and Centroid. An axis whose value the change made unsure stays open until a move in G90 names it. What is refused while it is open, what makes it known, and what stays a warning are as in #117. Before, `G50.1 X0.`, `G0 Y3.`, `G91 G1 X1.` passed with a warning.

- **Which axes.** Each axis that the old or the new transform touches, and for which two values differ: the one that the program wrote before the change, and the one that gives the same place of the tool after it. Where they are the same, it is no question: Z after a rotation or a mirror, an axis at the centre or on the mirror line, a full turn, and the axis of a second mirror that goes on.
- **An axis with no value yet** counts as open, as in #117.
- **The start of a rotation** needs no more than before: its first move must have both X and Y in G90, and that makes both known.
- **Polar coordinates** are not meant: their first move needs both a radius and an angle.
- **The messages** name a rotation, a mirror and a scaling, because one rule now holds for all three.

**Why.** What the sources say about the value that the control goes on from:

| Control | After the end of a rotation | After the end of a mirror | After the start of a scaling or mirror |
|---|---|---|---|
| FANUC | the first move must be absolute, and an incremental one can go wrong (B-64694EN-2/01 p.201). Nothing about an axis that the move leaves out | only that G50.1 names its axes with zeros (D74F-0210-PB11/02.1 p.161) | only the words of the codes (the same, p.160 and p.161) |
| Haas (96-8210 Rev V) | only that G69 ends it (p.260 and p.401) | that G100 moves no axis (p.423); not which value counts after it | a centre that is left out is the last commanded position (p.388); not which value an axis has that the next move leaves out |
| Centroid | only that G69 ends it (M-Series Operator's Manual, chapter 12, print of 2016-10-17, p.12-16) | a mirror is a G51, and only that G50 ends it (p.12-11) | a centre that is left out is the position on the display (p.12-11). In both examples there the first move gives X, Y and Z in absolute values |

So no source that we have gives the value, and FANUC's sentence speaks for the strict side. The rows of FANUC and Haas are from the page records in `data/ncfacts`: the pages of Haas could not be opened for this change, and no public copy of the FANUC manual from its maker was found. The Centroid chapter was read.

An example: after `G51.1 X0.`, `X10.` and `G50.1 X0.` the tool is at X-10. If the control goes on from X10, a cut of `G91 X-1.` ends 20 mm beside the one that is simulated. A move of Y says nothing about that.

**Checked.** The 44 public programs (`examples`, `plugin/package-tests`, `tests/fixtures`, `tools/gcode-rebuild`) on 12 controls, 528 runs: no message changes. None of them uses these codes, so this shows only that other programs are not touched. Programs that give each axis in the first G90 move have no new message (tests).

**Dropped.**
- *Keep the warning.* The program can pass on a guessed place.
- *An error for the first move that leaves the axis out.* As in #117: only what needs the value is an error.

**Cost to change.** `open_after` in `src/transform.rs` finds the axes, with rows in `tests/transforms/open_after_change.rs`. If a manual gives the value for one control, that control gets a condition there.
