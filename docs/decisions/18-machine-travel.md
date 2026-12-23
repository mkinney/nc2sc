## #18 - Machine travel: checked when it is given, and closed when a number is missing

**Decided.**

- `--travel` gives the travel of the machine. gcode-sim has no table of machines.
- With the travel alone, the program's extent is compared with its length. A note says that this is a check by size only.
- With `--work-offset`, each position is checked against the limits. This needs the limits as machine positions (6 numbers). The length alone does not say where machine zero is, so the two together are refused.
- Z needs the length of each tool, because the machine moves the spindle and the program gives the tip. An offset without a Z leaves Z to the check by size.
- A number that is needed and missing is an error: a work offset of the program that has no position when another one has it, or a tool with no length when the offset has a Z.
- Each work offset is measured apart, and Z also for each tool. A position belongs to the offset in force when the program wrote it.
- The levels of a cycle keep their work offsets too: G98 returns to the Z of the offset that it was written in. Where the higher of that Z and R counts, the two are compared as machine positions. When the machine position of one of them is not given, the return level is not known: a move of Z from there without an absolute Z is an error.
- An arc that starts at a position of one work offset and names its end or centre in another is refused when a travel is given. Its shape follows from the distance between the two zeros, and the simulation takes them as one.
- An arc that needs more than 100,000 chords is an error, with and without a travel, and so is an offset arc of cutter compensation. Before, its chords became longer than the tolerance.
- With cutter compensation (#1) the tool centre is checked, because that is where the machine goes. A compensated move is cut after later blocks are read, so it keeps the work offsets and the tool of its own block. A move after the lead-in that starts at a position of another work offset or tool is refused when a travel is given: its direction, and so the side of the offset, does not follow from the two numbers.
- Under a rotation, mirror, polar coordinates or scaling (#11), the place where the transform puts the tool is checked, not the programmed number. In polar coordinates X or Y gives both, so both are of the work offset in force. A transform that takes its centre from the position of the tool is refused when that position is one of another work offset and a travel is given. The 100,000 chords of an arc are counted at its scaled size.
- A subprogram (#9) runs in the work offset and with the tool in force at the call, each time that it runs.
- On Mazak (#7), a cycle block with L0 stores the data and moves nothing. The start level is that of this block, in its work offset.
- M61 names a tool and moves nothing. Z then stays a position of the tool that it was written with, until the program writes a Z.
- On Okuma (#8), G15 Hn selects work offset n for the blocks after it and G16 Hn for its own block (ncfacts `okuma-osp-p200m`, Programming Manual p.56); `--work-offset "G15 H3=X,Y,Z"` gives its position. Before the first G15 the control keeps the offset that was used last, which no option can name: with `--work-offset`, a move there is an error, never a position of G54.
- Grbl has one tool for the whole program (#3), so its length holds before the first `T` too. A block that Grbl refuses does not select its work offset.
- G53 positions are checked against the limits as they are. The unit must be set before one that is not zero; without limits no G53 number is read.
- The JSON report gets `travel`, only when `--travel` is given. No other field changes.

**Why.** An over-travel alarm in the middle of a job costs a setup, and a program with `G0 X500. Y500.` passed. A machine's travel must come from a source that the user can check, and a wrong table would pass a bad program. A check that leaves out one fixture or one tool without an error would look like a pass for the whole program.

G54 with a P is a separate offset on Centroid (`G54 P1` to `P12`, ncfacts `centroid-cnc12`, CNC12 mill manual p.253). gcode-sim takes it as separate on FANUC too: ncfacts has G54.1 with a P there and does not say what a P on G54 does, so this is the careful reading, not a fact. If the control ignores the P, the result is an error that asks for the position, not a wrong pass. A whole P in one block with G54 and a dwell, a cycle, a call, a G51 (its factor) or a G8 (contour control) can be of either, so with a travel that block is an error, also when the cycle is kept from an earlier block and this one runs it: write G54 in a block of its own. G80 runs no cycle, so a P beside it is of G54. G54.1 in the block of a G51 that scales by P is refused in the same way.

**Dropped.**

- One guess for machine zero (the high end of each axis, as on many mills): it is not true for every machine.
- `--work-offset` with one Z for all tools: the result would be wrong for every tool but one.
- The travel as an option of the web page: the page has no place for work offsets yet. It says in `limits` that the travel is not checked.
- The extent of all work offsets together: the distance between two fixtures is not in the program.

**Limits.** An arc is checked at the points of its chords, so it can go past a limit by at most `--chord` (0.002 mm) without an error. The tool length is taken as in force in the whole program.

**Cost to change.** `src/travel.rs` reads the options and `src/reach.rs` has the check. The report field `travel` is a format that others can depend on.
