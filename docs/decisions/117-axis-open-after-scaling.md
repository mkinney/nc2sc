## #117 - After a scaling ends, an axis that it moved is open until a G90 move gives it

This file adds to [11-transforms.md](11-transforms.md) and closes what [112-codes-in-one-block.md](112-codes-in-one-block.md) left to the owner. Both stay as they were written.

**Decided.** By the owner, in [#117](https://github.com/mkinney/nc2sc/issues/117#issuecomment-8213163727): after a scaling (G51) ends, an axis that the scaling moved stays open until a move in G90 names it. Before, a first move that left the axis out was a warning, and the axis then counted as known. So `G50`, `G0 X2. Y3.`, `G91 G28 Z0.` passed.

How the rule is read, on each control that takes G51 (FANUC, Haas, Centroid):

- **What is refused.** While an axis is open, each of these is an error: the axis in G91, also as a zero on the way to G28 or G30; an arc whose plane has the axis; a cycle, when the axis is Z, because the cycle goes back to that Z (a block with a repeat count of 0 drills nothing, so it passes, and Z stays open for the next hole); and a G51 or G68 that takes its centre from the axis.
- **What the message says.** That the control may go on from the scaled or from the programmed value, and the line that repairs it: a move in G90 that gives the axis.
- **What makes the axis known.** A move in G90 that names it, also the way to a G28 or G30, and a G53 in G90 that names it. Nothing else does: no move of the other axes, no end of a subprogram, no tool change, no work offset, no second G51 and its end, and no G28 or G30 without an axis. Such a G28 sends the axes home, but it does not give the program a value for them; the cost is that `G28` and then `G91 G28 Z0.` is an error, and the message gives the repair.
- **What stays a warning.** The first move without the axis, as before, and once. A program that gives the axis in G90 first has no new message.
- **Which axes the scaling moved.** Those whose scaled and programmed values differ when it ends. Centroid with I and J alone leaves Z as it is. Haas and FANUC scale Z by P too, but when Z is at the centre of the scaling at the end (`G0 Z5.`, `G51 X0. Y0. P2.` on Haas, back at Z5.), both values are the same, and Z is not open.

**Why.** No fact says from which value the control goes on. After `G51 Z0. P2.`, `Z5.` and `G50` the tool is at Z10. If the control goes on from Z5, a cut of `G91 Z-1.` is 5 mm lower than the one that is simulated, and a `G91 G28 Z0.` can start with a rapid down. A move of X and Y says nothing about that.

**Dropped.** An error for the first move itself when it leaves the axis out: the owner's decision is about what comes after it.

**Left open.** The same reason holds after a rotation (G69) and a mirror (G50.1, Haas G100): `G50.1 X0.`, `G0 Y3.`, `G91 G1 X1.` passes with a warning. It also holds after the start of a scaling, when the first move leaves an axis out. The decision names only the end of G51, so these are as before.

**Cost to change.** `open` in `src/transform.rs` holds the axes. For a mirror or a rotation, one condition in `open_after`, with rows in `tests/transforms/after_scaling.rs`.
