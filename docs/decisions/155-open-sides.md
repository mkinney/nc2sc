## #155 - sheet-sim: scrap that is meant to stay in a notch, and an outline with a side missing

**Decided.**

1. *Scrap that stays in a notch is the warning `open-cut`, not the error `not-closed`.* This holds for both rules of `not-closed` (the ends of a cut, and two places of its path). All of these must be true after the last cut:
   - at least three quarters of the metal along the inside of the path, between the two near places, is one piece that hangs on the sheet;
   - at least three quarters of the metal along the outside of it is one part that came out;
   - the same cut goes on along that part, on the same side, for more than 5 kerfs outside of the two places.

   The warning gives the width of the metal that holds the scrap, and says that a wanted piece does not come out.
2. *An outline of which only a lead comes back to its path is the warning `open-cut`.* A cut that parts nothing counts as closed when an end of it is within a kerf of its path. It now gets the warning when the largest loop that an end closes has less than a quarter of the area of the whole path and less than a third of its length. The other checks of such a cut still run.
3. *The text of `not-closed` names `--tabs`.* A tab on purpose looks the same as a missed end, so it stays an error without the option.

**Why.**

- Rule 1 refused correct parts. In 90 variants of the program in the issue, `main` refused 48 with `not-closed`; now none is. 24 passed before and pass now. The other 18 are refused for their pierce or their lead, as before.
- The third condition keeps an error that is right. A wanted part that fills the notch of another part, and is missed at the mouth, has the same metal on both sides. Without the condition its 12 test programs passed with a warning. Such a part is a cut of its own, with only a lead past the gap.
- When the part round the notch does not come out, nothing is excused: with the second cut forgotten, each verdict is as on `main`.
- Rule 2 is a warning, because the path does not say whether a side is missing or a slot is meant. 36 of 48 programs with a forgotten side passed in silence; now all 48 have a message.

**Dropped.**

- To tell the lead from the outline by its angle or its corners: #124 tried this three times, and each version let a wrong program pass.
- An error for rule 2: a small closed shape with a long lead can look like it.

**Can be wrong without notice.** Nothing new is silent. A wanted piece that fills a notch, is missed at its mouth, and is cut in one go with the part round it now has the warning only. A lead-out beside a side that parts a slug of more than one kerf squared makes the cut one that parts something, and then no missing side is named, as before.

**Not changed: the limits of points 3 and 4 of the issue.** They are in [96-rebuild-limits.md](96-rebuild-limits.md) under "Can be wrong without notice".

**Cost to change.** `MOSTLY` and `scrap_stays` in `sheet/src/gap.rs`, `only_a_lead_closes` in `sheet/src/cuts.rs`.
