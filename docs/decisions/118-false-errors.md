## #118, #119, #120 - False errors of the holder check, the threads and the travel check, and what these checks cannot see

**Decided.**

Contacts at exactly a radius (#119):

- A column within 1e-9 mm of a tool's radius (`dexel::ON_RADIUS`) is taken or left by the rounding of its distance, so a way back along the same slot could take a column that the way out had left: a false `rapid-into-stock`. The tool still takes it, but it is no cut to report when an earlier proper cut (at feed, with the spindle on) had this same column at exactly its own radius, from the same side and as deep, and left it (`src/edges.rs`). Everything else that a rapid takes stays an error: a wall that an earlier pass left short of the column, the raw side of the stock, a thin wall reached from its other side, and what only a rapid or a stopped tool reached before.
- A side contact of exactly 0.01 mm is touching, as the text of the check says.
- A tool that goes straight up from a graze (contact of up to 0.01 mm) does cut with its flutes what stands beside them on the way. That is no finding, and only what the flutes do not reach stays remembered. This corrects [17-holder-fixture.md](17-holder-fixture.md), which kept all of it, so that one retract in one block or in two gave different findings.

Threads (#118):

- On Haas, G74 and G84 start the spindle themselves, with no M3 or M4 before them (Mill Programming Workbook 2015, p.82 and p.83), so a stopped spindle or a tool change before them is no error. They need an S above 0. The next cut after the cycle needs its own M3 or M4. This replaces, for these two codes on Haas, the rule of [16-threads.md](16-threads.md) that M3 or M4 must come again after M6, which [106-spindle-stopped.md](106-spindle-stopped.md) left unchanged for taps.
- On Mazak in G94, F of G74 and G84 is a feed or the pitch by a parameter and H, and no program says the parameter. The user can say it with the tap: `f=feed` or `f=pitch` in the tools list. Without it the pitch stays an error. `f=feed` also needs a G94 in the program, because a parameter sets G94 or G95 at power-on. H decides too, so when the cycles of one tap have different H words (none counts as one), the pitch is an error from there on. The H of a cycle block with L0 counts too: it taps no hole, but the holes of the blocks after it use its words.
- A tool whose radius is under half the diagonal of a cell can fall between the columns: it cuts nothing, and the report looks right. When such a tool goes below the top of the stock over the stock, at feed or at rapid, it is an error (`grid-too-coarse`), once for each tool. Over the stock means that its circle touches the stock, so one that only passes a corner outside it is no error.
- Before the full turn of a thread mill, a way that comes in from a wall, nearer to the axis of the coming helix than its radius, and goes out again (each by more than 0.01 mm) has cut a wall with no thread: `thread-pitch`, on the line that cut it. This holds however closely the mill fits. A straight move is looked at where it is nearest to the axis, and an arc where it is nearest and farthest, not only at the ends. The arc itself is looked at, not its chords, so `--chord` changes nothing here. A way in that only goes out, and any way in around a boss, passes.

Travel (#120):

- With a travel given, one tool used with two length offsets (H; on Okuma the H of G56) is an error (`travel-tool-length`), once for each tool: `--tool-length` has one length for it. H0 is no offset, but on LinuxCNC it is the offset of the tool in the spindle (LinuxCNC 2.9.7, p.952, for a nonrandom tool changer), as G43 with no H is there and on PathPilot and grblHAL. No source here says what H0 is on PathPilot and grblHAL, so it is read as on LinuxCNC there: a second offset is then an error and not silence. An H that is not the T number stays allowed. A bare H counts on FANUC, Haas and Centroid only, and there beside every code that passes with nothing said (for example a dwell, a stop mode, a transform, G5.1, G8, and G103 and G187 on Haas): the facts of these controls name no H for those codes. It counts beside G28, G30 and G53 too: no fact says what it does there, and an error is better than silence. It does not count beside a code with an H of its own (G10, G37, G65). On LinuxCNC and PathPilot a G43.1 gives the length itself, in place of the one in force (LinuxCNC 2.9.7, p.952), so it is an offset of its own: with an H, or with a G43.1 of another length, the tool has two.
- When an arc on Grbl starts at a position of another work offset, it is not known if Grbl refuses the block, and with it the work offset that the block selects. The error now says that the travel of the lines after it is not checked for sure. The block is taken as run.
- The chords of an arc are counted at the size that is cut, also when G51 makes it smaller, with the factor of the plane of the arc only. Each chord still stays within `--chord` of the arc.

**Why.** A false error on a right program teaches the user to skip the report, and a check that cannot see must say so. The contact cases came from rounding and from the order of two blocks, not from a rule: 24 of the 81 slots of #119 failed on the way back.

**Dropped.**

- To take each column at exactly the radius, or to leave each: the way back agrees then, but each wall on a column moves by half a cell. Taking them made the removed volume of the LinuxCNC and Haas test parts 0.39% too large at a 0.05 mm grid (0.007% without), and the rebuild lane fails over 0.2%. Leaving them would also hide a rapid into the raw side of the stock.
- To excuse a column at exactly the radius when the next column towards the axis is already down (the first version of this change). That is true beside every wall, also one that stopped up to a whole cell short, so rapids that each took a cell off the wall passed with nothing said.
- To take F on Mazak as a feed when F over S fits the pitch of the tool, and as the pitch when F does: then the program is checked against a reading that was chosen to fit it.
- To make `--tool-length` take H numbers: a new format of the option, and the simple rule (one offset for each tool) covers ordinary programs.
- To read the grid finer under a small tool: `--res` is the user's choice, and the memory grows with it.

**Cost to change.** `f=` is a field of the tools list that users write, so its two words must stay. The rule name `grid-too-coarse` is new in the report. The rest is inside the checks.

**Decided elsewhere.** A FANUC block with only R under G74 or G84 (#118, item 3) is point 1 of [98-cycle-blocks.md](98-cycle-blocks.md): G74 taps there and its pitch is checked, and G84 is an error, because no fact says that it taps. A cycle block with only R and the travel check (#120, item 1) belongs to #98 and #101.
