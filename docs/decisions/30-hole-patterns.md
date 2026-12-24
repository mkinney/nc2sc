## #30 - Equal holes are one hole and a pattern of it

**Decided.** `--rebuild` looks for patterns in the drilled holes and writes each as one hole and a SolidCraft feature pattern (`solid.pattern.rectangular` or `solid.pattern.circular`).

- *Equal* is the same tool number, diameter, point angle and depth.
- *Three layouts:* a row of three or more at one pitch, a full grid of two or more each way at right angles, a full bolt circle of three or more at equal angles. The one with the most holes is taken first. Four holes in a square along X and Y are a grid; turned, they are a bolt circle.
- *Nothing is added.* Each copy is on a hole that the program drills. A grid with a hole missing, or part of a bolt circle, is not filled up.
- *Nothing is moved far.* A copy is at most 0.005 mm from the drilled hole, 0.4 of `--tol` or one cell, whichever is less. #30 asks for 0.01 mm. The rounding of an inch program to 4 places alone moves two holes up to 0.0036 mm apart.
- *The check sees the pattern.* The comparison with the simulation cuts each copy where the pattern puts it, from the rounded numbers that are in the script.
- *The report* (a format that others read) gets `rebuild.patterns`: `kind` (`row`, `grid` or `circle`), its sizes, `holes` (places in `rebuild.holes`, from 0, the copied one first) and `lines`. `rebuild.holes` is as before: every hole, with the centre that the program gives.

**Why.** The rebuilt model is there to be edited. With 20 features for 20 equal holes, a new hole size is 20 edits. #30 also names chamfers along an edge; patterns come first because the program states them exactly and SolidCraft documents the commands for cut cylinders.

**Can be wrong without notice.** A pattern is our reading of the program, not something it states: holes that stand in a row by chance become a row. The shape is the same; only what an edit changes is different.

**Sources.** SolidCraft's public documentation at its tag `v0.67.0`: `docs/feature-patterns.md`, `docs/book/command-guides/solid.pattern.*.md` and `skills/solidcraft-modeling/reference.md` (MIT OR Apache-2.0). None of its text or code was copied.

**Dropped.**
- Patterns from the order of the program: a CAM program drills in the order of the shortest way.
- SolidCraft's `skip` for a grid with holes missing, and parts of a bolt circle: each needs a rule for when the guess is good enough.
- A pattern of a pocket or of a slot: later.
- An option to switch patterns off: a design with single holes can be made from `rebuild.holes`.

**Cost to change.** The search is in `src/rebuild/patterns.rs`; `script.rs` writes the commands. A new `kind` in the report needs a note for its readers.
