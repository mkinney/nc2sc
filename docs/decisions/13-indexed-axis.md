## #13 - An indexed A axis: a bar that is cut from several sides

The program turns A with G0 while the tool is clear, and then cuts at that angle. A cut while A turns stays an error in this step.

**Decided.**

| Case | Choice |
|---|---|
| How the bar is kept | One height map for each angle of the program, in the work coordinates at that angle. At each turn the metal along every column is worked out again from the bar's own cross-section and the cuts of all other angles, with the air that they left under the top. The sweep, the holder check and the messages are the ones of 3 axes |
| Which way A turns | From a page, or from the user. Haas: the right-hand rule along X+ gives the positive direction of the tool, and the table turns the other way (Haas Rotary/Tailstock Operator's Manual 96-8260 p.29), so at A90 the front (Y-) is on top. For every other control the user gives `--a90-top front` or `back`; without it nothing runs. The report says in plain words which side is on top, and to look at the machine |
| Which A words are read | G0 in force in the block, with only codes beside it that set modes. In a feed move, an arc, a cycle or a call, in G93, with cutter compensation on, with no decimal point on a control that may read it in 0.001 degree (Haas Workbook 2015 p.30), or negative in G90 on FANUC (the sign can be the direction of the turn, parameter 1008 bit 1, B-64697EN/01 p.212): the error `axis-not-simulated`. B, C, U, V and W: as before |
| After such an error, or G28, G30 or G53 with A | The angle is not known. Nothing is cut until the next plain `G0 A`, and a move into the bar's circle before it is an error (`a-not-known`) |
| G28 or G30 with no axis | It turns A too (Haas 96-8210 p.371): a warning |
| A turn with the tool low | An error when any part of the tool, with the spindle nose when it is given, is inside the circle that the bar or the chuck sweeps, anywhere on the way of that block (`a-turns-low`). A whole turn (`G91 A360.`, or A0 to A360) counts as a turn on every control: where the control would not move A there, that is an error too many and never a false pass |
| Chuck and tailstock | Cylinders about the line of A. A cutter, shank, holder or nose in one is an error at any angle. Without a chuck: a warning that it was not checked |
| The tip below the bar | An error past `--through` (0 when not given) |
| More than one work offset | An error: the line of A is given for one |
| No A word before the first cut | A0 is taken, with a warning |
| Controls | LinuxCNC, PathPilot, FANUC, Centroid, Haas, grblHAL, Mach3, Mach4. Grbl, Mazak, Okuma and SINUMERIK are refused with a bar |
| The JSON report | A new part `bar`, only in a run with `--bar`. A run without one has no new key |
| The web page and the plugin | They cannot do it yet: the A word stays an error, and its text says so |

**The model** is compared from each angle of the program and from A0, A90, A180 and A270, with the bar and the model turned together. A face is judged at the angle that cut it, where it is a floor and exact. From another angle it is a wall that is known to half a cell, so there only model material that is gone counts. A wrong direction or a wrong angle is over-cut on one side and metal left on the other (`tests/indexed_axis.rs`).

**Why one map for each angle.** Measured on one PC, release build, one thread, at a grid of 0.1 mm: 60,000 moves of 1 mm with a 6 mm flat mill, a hexagon 22.07 mm across flats on a round bar of 110 x 28 mm. By hand its volume is 46,401.0 mm3.

| Way | Memory | Time | Volume left | Across flats |
|---|---|---|---|---|
| Voxels, one bit each | 11.3 MB | 5.8 s | 46,305.6 mm3 | 22.00 mm |
| Voxels at 0.05 mm, measured with a hexagon of 22.00 mm, which is on their grid | 87.8 MB | 41 s | - | - |
| Dexels in three directions | 31.6 MB | 5.5 s | 46,400.7 mm3 | 22.07 mm |
| **One map for each angle** (whole run: reading, checks, report) | 61 MB, the program and its moves included | 1.6 s | 46,400.2 mm3 | 22.07 mm |

- Voxels are wrong by up to half a cell in depth. That is the size of the tolerance, on the one face that 3-axis runs have exactly.
- Dexels in three directions are right here. They were a cutter-only prototype: the holder check, the comparison and the messages would all have to be written again for them.
- The other two were prototypes that are not in the repository. The chosen way is measured by `cargo test --release --test indexed_random -- --ignored --nocapture`.

**Correctness.** Two holes from A0 and A90 that meet take their common part once: the volume is right to 0.5 % (`tests/indexed_axis.rs`). A groove 2 mm deep all round the bar, cut at 72 angles, 60,000 lines: the part's volume is 53,702 mm3 against 53,708 by hand. `removed_mm3` adds up the cuts, each to half a cell, and is 0.4 % too high there. Random cuts at random angles on three bars agree with a plain test of 20,000 places each (`tests/indexed_random.rs`).

**What many angles cost.** The groove at 72 angles takes 5.4 s and 370 MB at 0.1 mm. A map costs 12 bytes a column while the program is at another angle, and all maps together have at most 40,000,000 columns: 129 angles for this bar at 0.1 mm, 32 at 0.05 mm. More is an error that asks for a coarser grid.

**The web page and the plugin.** The same programs as WebAssembly in node, on the same PC:

| Program | Grid | Time | Memory |
|---|---|---|---|
| Hexagon, 6 angles | 0.1 mm | 2.3 s | 43 MB |
| Hexagon, 6 angles | 0.2 mm | 0.75 s | 19 MB |
| Groove, 72 angles | 0.1 mm | 7.2 s | 370 MB |
| Groove, 72 angles | 0.2 mm | 1.9 s | 99 MB |

So the way fits there too. Their limit of 1,000,000 columns (`convert/src/limits.rs`) is for one map: this bar has 308,000 columns at 0.1 mm, so with that limit for all maps together only 3 angles fit at 0.1 mm, and 12 at 0.2 mm. When the page gets this, that limit has to count 12 bytes for a map that is put away, not the 26 of the one in use.

**3 axes stay as they are.** The new code is not used without `--bar`. All 40 stored programs on all 12 controls, with and without a tools list and a model (960 runs), give the same report, heights, cut lines and count of work as `main`, to the last bit. The best time of 36 repeats of two of them, on a busy PC, is 1.19 s on `main` and 1.21 s here, which is within the noise.

**Dropped.**

- To take a direction for Mach3 from its manual (p.108, positive is anticlockwise "from the workpiece"): it can be read as the turn of the tool or of the bar.
- To guess the direction from the model (the way that fits): a wrong program would then choose its own direction and pass.
- To keep one stock for all angles and cut it by a tilted tool: each check of 3 axes would need a second form.

**Limits.** A wall that was cut at another angle is known to half a cell, so a rapid nearer to it than that can be reported or missed. The end faces of the bar are compared only from above. The chuck has no jaws of its own: its diameter must hold them. A fixture box is not checked against the turning bar. The tool stands upright at each angle, so there is no undercut within one angle.

**What is left in #13.** The web page and the plugin; a cut while A turns; Mazak, Okuma, SINUMERIK and Grbl; more than one work offset; a colour map of the deviation; `--rebuild` and `--probe` with a bar.

**Cost to change.** A page that settles the direction of a control is one more case in `Setup::side` (`src/rotary/mod.rs`). Cutting while A turns needs another stock: the maps hold only for a fixed angle.
