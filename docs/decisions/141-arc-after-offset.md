## #141 - An arc right after a change of the work offset

**Decided.** With no travel given too, an arc is an error (`arc`) when an axis of its plane starts at a number of one work offset and its end or its absolute centre on that axis is a number of another. When only the axis across the plane does so (Z of a helix in G17), it is a warning (`arc-work-offset`), once at that arc.

- An axis that the block does not name stays where the machine is, and an incremental end or centre counts from the start. So a full circle, an arc in G91, and an arc that leaves out the axis that was not moved keep a known shape, and stay accepted.
- In polar coordinates (G16) X and Y both come from the radius and the angle, so naming one of them counts for both.
- The rule is the same on all 12 controls. Okuma's `G15 Hn` and `G16 Hn` and SINUMERIK's G54 to G57, G500 and G505 to G599 count as work offsets. The SINUMERIK reader keeps them apart for this check only: `--travel` is still an error there.
- With `--travel` nothing changes, except for the polar case: an arc from another work offset was an error already (#18), also for the axis across the plane.

**Why.** gcode-sim takes all work offsets as one zero. For a straight move or a hole that changes the place of the cut. For such an arc it changes the shape: the machine cuts another circle than the one simulated, or refuses the arc because its radii differ. The program does not give the distance, so no answer is right, and the run said PASS.

This is geometry and needs no fact of a control.

**Dropped.**

- A warning for the plane axes: the run would still say PASS for a shape that is not known.
- An error for the axis across the plane: a ramp down from the clearance height of the offset before is plausible in a right program. Its circle and its end are right, and only its slope is not known.
- The straight move from one offset to the next: its end is right, and each program with two offsets has one.

**Cost to change.** `src/arc_offset.rs` has the whole rule.
