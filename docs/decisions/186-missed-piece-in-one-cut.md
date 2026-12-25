## #186 - A piece missed in a notch is an error in one cut too

This extends rule 1 of [183-metal-left-in-a-notch.md](183-metal-left-in-a-notch.md) to a cut that goes round the piece and the part in one go.

**Decided.**

1. *It is the error `not-closed`, as in two cuts, when the cut goes across the mouth of the notch and stops short.* All of these must be true after the last cut:
   - the two near places of the path have the shape of a missed end (the rules of [96-rebuild-limits.md](96-rebuild-limits.md));
   - at least three quarters of the metal along the inside of the path, between the two places, is one piece that hangs on the sheet;
   - at least three quarters of the metal along the outside is one part that came out, or that same held piece, and for more than one kerf the held piece is on both sides of the path: there the cut goes across the mouth;
   - the same cut goes on along that part for more than 5 kerfs outside of the two places.
2. *A gap that is nearly as wide as the piece is the warning `open-cut`*, as for a missed part in a chain (rule 5 of [155-open-sides.md](155-open-sides.md)).
3. *`--may-stay` allows it for one place*, as in two cuts. Each notch is named on its own, as in #182.
4. *An open notch gets no finding*, also with a narrow mouth. The part is along all of its outside, so no cut goes across the mouth. With a loop at each lip, the sheet is outside of the loop, but its slug is inside: that is no cut across the mouth.
5. *A gap within `--tabs` is the note `tab`*, as in two cuts, also when it is wide for the piece. A wider gap keeps its error or warning. Each notch is judged on its own.

**Why.**

- The place was found, and then dropped, because the part that came off along the path is more than half as large as the piece. That rule is for a slug and its leads. Round a notch the part is nearly always the larger one.
- The issue says that a right part whose scrap stays in the notch is the same path. That is true only when the program cuts across the mouth, for example with a lead-in. Only the user knows then what is wanted, so the error names the option, as in #183.
- 4,000 random programs in one cut, 1,000 of each kind, straight sides, turned and mirrored:

| Kind | Before: no message about it | Now |
|---|---|---|
| Piece missed, gap 1.3 to 4.8 kerfs | 1,000 | 940 `not-closed`, 14 `open-cut`, 46 none |
| Piece comes out | 1,000 | 1,000 |
| Open notch, the lead elsewhere | 1,000 | 1,000 |
| Open notch, the lead at its mouth | 1,000 | 999, and 1 `open-cut` |

Of the 46, 22 have a warning for their leads.

**Dropped.**

- A finding for each notch with a narrow mouth: a right part with such a notch is common, and nothing in its path says that a piece is missed.
- No area rule at all: a lead in a slug would be named again (#121).

**Can be wrong without notice.** A piece whose whole side at the mouth is forgotten: the path is that of an open notch. A cut across the mouth of less than one kerf. A gap that is too wide for the piece by the rules of the shape. The other way round: a right open notch whose lips are thinner than the kerf gets the error, because the cut takes the lips away and leaves a cut across the mouth. So does an open slot with a flat lead-in over its mouth; a steeper lead-in has no finding.

**Cost to change.** `across_mouth` in `sheet/src/gap.rs`.
