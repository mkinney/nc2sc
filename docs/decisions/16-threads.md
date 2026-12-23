## #16 - Taps, thread mills and G33.1

**Decided.**

- Two tool kinds, `tap` and `threadmill`, each with a pitch, from the tools list only. A tool comment that names a tap still gives no shape (an error, as before): reading it is #59.
- Both remove nothing. They are checked against the stock as cut so far: no metal inside the thread's minor diameter (D - 1.0825 P, the 60 degree basic profile of ISO 68-1 and ASME B1.1), some metal inside its major diameter.
- These are errors, so the run cannot pass: no hole, a hole too shallow or too small, a thread not wholly inside the stock out to its major diameter (for a boss, out to its crest), no metal for the thread, a pitch that is not the tool's (more than 1% off) or that the program does not give, a tap that feeds into metal outside a tapping cycle, a grid too coarse to see the hole.
- A thread mill is checked arc by arc where it cuts metal: each arc about the axis of a thread must rise at the tool's pitch, a flat one included. Each entry into metal needs a full turn, counted from where the helix first meets metal to where it last does: turns in air before or after cut no thread. A move straight along Z in metal is an error. An arc about another axis is a lead-in or a lead-out only when it joins a whole thread with no move between; its pitch is not checked. Any other arc in metal with no full turn about its axis is an error, so a thread at one axis does not stand in for a part of one at another. A whole helix that meets no metal ends the entry, and so does a straight move, or an arc of a helix of less than a full turn, where it leaves the metal, also when it goes into metal again further on. Such a move is looked at in pieces of 1/16 of the tool's radius, and with the tool standing at the ends of each piece. Only free space narrower than one piece, or than the grid can show, can be missed.
- An arc of less than a turn may be off by one unit of the last usual decimal of Z (0.001 mm, 0.0001 inch), because that can be more than 1% of a small rise. All the arcs of a helix together must still be within 1%.
- A good thread gives one warning for its tool, because the shown part has no thread.
- G33.1 (LinuxCNC p.947 and p.948, and PathPilot) runs as a feed down and back to the start, at the pitch K. Any form that is not straight down is an error. No fact says whether it stays in force, so a block with axis words and no motion code after it is an error too. So is another motion code, or G28, G30 or G53, in its block: one G code of a modal group is the limit (LinuxCNC p.920; PathPilot 1100MX programming p.4), and only one of the two motions could be run.
- A tool of another shape in a tapping cycle is cut as that shape, as before, now with a warning.
- A thread needs a turning spindle: M3 or M4 (or FANUC M29) and an S above 0 in force, else `cut-spindle-off`. M3 with S0 leaves the spindle still (LinuxCNC p.979 and p.995; PathPilot 1100MX programming p.20), and G33.1 needs it turning (LinuxCNC p.948). No S at all is the same error, as nothing says that the spindle turns. G33.1 with a tool that is not a tap needs it too, also in air (`rigid-tap`).
- For a thread, M6 stops the spindle and ends M29 (LinuxCNC p.606 and p.979; Haas 96-8210 Rev V p.471): M3, M4 or M29 must come again. In one block M6 comes before M3 (LinuxCNC p.927). The facts of FANUC, Centroid and Mazak do not say it; there it is the strict side, as nothing says that the spindle turns again. LinuxCNC can be set to keep the spindle on (`TOOL_CHANGE_WITH_SPINDLE_ON`, p.606); that setting is not known here, so the default is taken.
- With cutter compensation (#1) a thread mill is checked on the offset path that its centre takes. A move that waits for the next one keeps the spindle state of its own block.
- Under a rotation, mirror or scaling (#11) a thread is checked and listed where the transform puts it. A scaled helix has a scaled pitch. The pitch of a tap stays F over S (or F in G95): on Haas, the one control here that runs a cycle with Z scaled, G51 applies to positioning values (96-8210 Rev V p.388). A mirror also changes the hand of a milled thread, which is not checked.
- The JSON report has two new fields, `run.threads` (at most 1000) and `run.threads_count`. No field changed.

The pitch rules, from `data/ncfacts`: F over S in feed per minute (LinuxCNC p.972; Haas Mill Programming Workbook 2015 p.88 and p.89), F in feed per turn (FANUC America D74F-0210-PB11/02.1 p.187), the lead Q on Centroid (CNC12 p.259). On Mazak, F of G74 and G84 is a feed or the pitch, by H and parameter F94 bit 6 (H740PB0041E p.208, p.216, p.220 and p.221), and a parameter sets G94 or G95 at power-on (p.34): F counts as the pitch only after a G95 in the program, where both readings agree, and else the pitch is not known, an error. A new feed mode drops the old F (LinuxCNC p.975), and G96 drops S, on every control: the pitch is then not known, which is an error and never a wrong pass. FANUC M29 stands in for M3 (D74F-0210-PB11/02.1 p.189); on Haas M29 is an output relay.

**Why.** A wrong tap drill, a tap too deep in a blind hole or a wrong pitch is scrap or a broken tap. The issue asks for a warning under a missing or shallow hole; a warning alone would still let the run say PASS, so it is an error.

**Dropped.**

- Cutting a tap as a cylinder of its major diameter: it would hide a missing hole, which is the main thing to find.
- Drawing the helical surface: a Z-dexel column has one top, so it cannot hold a groove in a wall.
- A tap at plain feed (G1) taken as a thread: nothing in the program says that it is in step with the spindle.
- Checking the spindle's direction and the hand of the thread: no tool field gives the hand.

**Cost to change.** The bounds are constants in `src/threads.rs`, `src/thread_hole.rs` and `src/thread_check.rs`. The report fields are read by others once released.
