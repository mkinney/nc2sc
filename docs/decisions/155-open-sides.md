## #155 - Scrap that is meant to stay in a notch, an outline with a side missing, and the side of the stock in `--rebuild`

**Decided.**

1. *Scrap that stays in a notch is the warning `open-cut`, not the error `not-closed`.* This holds for both rules of `not-closed` (the ends of a cut, and two places of its path). All of these must be true after the last cut:
   - at least three quarters of the metal along the inside of the path, between the two near places, is one piece that hangs on the sheet;
   - at least three quarters of the metal along the outside of it is one part that came out;
   - the same cut goes on along that part, on the same side, for more than 5 kerfs outside of the two places.

   The warning gives the width of the metal that holds the scrap, and says that a wanted piece does not come out.
2. *An outline of which only a lead comes back to its path is the warning `open-cut`.* A cut that parts nothing counts as closed when an end of it is within a kerf of its path. It now gets the warning when the largest loop that an end closes has less than a quarter of the area of the whole path and less than a third of its length. The other checks of such a cut still run.
3. *The text of `not-closed` names `--tabs`.* A tab on purpose looks the same as a missed end, so it stays an error without the option.
4. *`--rebuild` looks at the whole partial cell, not only at the side of the stock.* This extends rule 3 of [96-rebuild-limits.md](96-rebuild-limits.md). The partial cell at the +X or +Y side gets a grid of at least eight columns for each cell on both axes. It gets at least three across the narrowest tool of the program, up to 32 for each cell. A cut there that the model does not have within one cell is named, in the same warning. The side itself is judged as before. The verdict does not change.

**Why.**

- Rule 1 refused correct parts. In 90 variants of the program in the issue, `main` refused 48 with `not-closed`; now none is. 24 passed before and pass now. The other 18 are refused for their pierce or their lead, as before.
- The third condition keeps an error that is right. A wanted part that fills the notch of another part, and is missed at the mouth, has the same metal on both sides. Without the condition its 12 test programs passed with a warning. Such a part is a cut of its own, with only a lead past the gap.
- When the part round the notch does not come out, nothing is excused: with the second cut forgotten, each verdict is as on `main`.
- Rule 2 is a warning, because the path does not say whether a side is missing or a slot is meant. 36 of 48 programs with a forgotten side passed in silence; now all 48 have a message.
- Rule 4: on 3,000 random programs (walls at an angle to the side, slots, plunges, faces, steps, arcs, balls), no warning was lost, 134 more programs have one, and no verdict or count of columns changed. 130 of the 134 are narrow cuts put into the strip on purpose. The run time was the same. None of the 389 walls at 2 to 60 degrees to the side was named by mistake, so there is no extra rule for these.

**Dropped.**

- To tell the lead from the outline by its angle or its corners: #124 tried this three times, and each version let a wrong program pass.
- An error for rule 2: a small closed shape with a long lead can look like it.

**Can be wrong without notice.** Nothing new is silent. A wanted piece that fills a notch, is missed at its mouth, and is cut in one go with the part round it now has the warning only. A lead-out beside a side that parts a slug of more than one kerf squared makes the cut one that parts something, and then no missing side is named, as before.

**Not changed: the limits of point 3 of the issue,** and the very short cut that can be named where an edge meets the side of the stock at a shallow angle. They are in [96-rebuild-limits.md](96-rebuild-limits.md) under "Can be wrong without notice".

**Cost to change.** `MOSTLY` and `scrap_stays` in `sheet/src/gap.rs`, `only_a_lead_closes` in `sheet/src/cuts.rs`, `src/rebuild/sides.rs`.
