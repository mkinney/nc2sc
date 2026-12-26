## #186 - A piece missed in a notch is a warning when one cut goes round the piece and the part

This adds to rule 1 of [183-metal-left-in-a-notch.md](183-metal-left-in-a-notch.md), which stays as it is for a piece and a part in two cuts.

**Decided.**

1. *It is the warning `open-cut`, and the program passes.* The text says what is left behind, where, and how wide the metal is that holds it. All of these must be true after the last cut:
   - the two near places of the path have the shape of a missed end (the rules of [96-rebuild-limits.md](96-rebuild-limits.md)), or the gap is nearly as wide as the piece (rule 5 of [155-open-sides.md](155-open-sides.md));
   - at least three quarters of the metal along the inside of the path, between the two places, is one piece that hangs on the sheet;
   - at least three quarters of the metal along the outside is one part that came out, or that same held piece, and the held piece is there for more than one kerf;
   - there the held piece is on both sides of the path, for more than half a kerf without a break: the cut goes across the mouth. A place at the inside that lies behind another leg of the path does not count;
   - the same cut goes on along that part for more than 5 kerfs outside of the two places.
2. *There is no error for it.* The error was to stay where no lead and no loop can explain the cut. No such case is left: see "Why".
3. *The warning says nothing against the rest of the cut.* It does not take away the pass for a flat lead-in (rule 5 of [156-flat-lead-in.md](156-flat-lead-in.md)): that can be the same lead.
4. *Each notch is named on its own*, as in #182. A place of `--may-stay` counts for its notch: the text then says that the metal may stay.
5. *An open notch gets no finding* when no cut goes across its mouth, also with a narrow mouth or with corner loops at its lips. The part is along all of its outside, or a loop goes through the sheet there and has its own slug on its inside.
6. *A gap within `--tabs` is the note `tab`*, as in two cuts, also when it is wide for the piece. A wider gap keeps its warning.

**Why.**

- The place was found, and then dropped, because the part that came off along the path is more than half as large as the piece. That rule is for a slug and its leads. Round a notch the part is nearly always the larger one.
- The issue left "error or warning" open: a right part whose scrap stays in the notch is the same path. The first versions made it an error, with one more exception for each kind of right part that was refused: loops at the lips, flat leads over the mouth, square leads, arcs. A lead with a corner was still refused, and with the corner on the line of the mouth its path is the path of the issue. To refuse a right program is worse than only to warn of a missed piece ([the triage in #187](https://github.com/mkinney/nc2sc/pull/187#issuecomment-8084715283)).
- A cut can also come near the other lip far from its leads. That is still no proof: the top of the plate can run past the lip of an open notch and come back, for a sharp corner. Of 300 right parts with such an overcut, `main` passes all, and the version with the error refused 143.
- Made-up programs, on plasma (kerf 1, 1.5 and 2), laser (0.2) and waterjet (0.8), turned and mirrored, with and without `--tabs`, and with G41.1 or G42.1 on plasma. The shapes are plain, two notches, a narrow mouth, chamfers, and loops at the lips. `89d02cb` is the version with the error:

| Kind | Programs | `main` passes, plate whole | `89d02cb` refuses | Refused now | Warning that `main` does not give |
|---|---|---|---|---|---|
| Open notch, a lead with a corner | 6,400 | 5,663 | 237 | 0 | 1,445 |
| Open notch, a straight lead at 0 to 60 degrees | 16,000 | 14,707 | 0 | 0 | 2,736 |
| Open notch, a tangent arc, or a line and an arc | 5,200 | 3,203 | 0 | 0 | 728 |
| Open notch, an overcut at a lip | 300 | 300 | 143 | 0 | 191 |

- None of these programs that `main` refuses passes now. Outside of them there is such a program: a right bracket with an open notch that is large against its rim, and an arc lead near the other side, is `cut-after-drop` before this change and passes with it, with the note `flat-lead-in` and the warning `open-cut`. That new result is the right one. Many of the leads come near the other side on purpose, so this is not the share of warnings in normal work.
- 600 missed pieces as in the issue, 5 to 20 kerfs wide, with gaps of 1.4 to 4.8 kerfs: 598 have the warning, 2 have no message. `main` has no message about the piece in any of them.

**Dropped.**

- The error `not-closed`, and the rules for when it is sure (the side in line with the gap, a lead of its own, the lip within 2.5 kerfs): see above.
- A finding for each notch with a narrow mouth: a right part with such a notch is common, and nothing in its path says that a piece is missed.
- No area rule at all: a lead in a slug would be named again (#121).
- A longer run on both sides (1.25 kerfs) in place of the look for another leg of the path: it lost missed pieces that are hardly wider than their gap, and still named right loops with a slant of 6 degrees.

**Can be wrong.**

- *A missed piece passes, with the warning only.* The same piece in two cuts is the error, so one cut and two cuts do not agree. Read the warnings before you cut.
- *A right part gets the warning*: an open notch with a lead or an overcut that comes to within 5 kerfs of its other side, and one whose lips are thinner than the kerf.
- *A missed piece has no message*, as on `main`: a piece whose whole side at the mouth is forgotten (the path is that of an open notch); a cut across the mouth of less than one kerf; and a gap that is too wide for the piece by the rules of the shape, so most pieces that are less than two kerfs wider than their gap. A mouth that is cut in line with the top of the plate had no message either; it has the warning since [188-missed-piece-in-line.md](188-missed-piece-in-line.md).

**Cost to change.** `across_mouth` in `sheet/src/gap/mouth.rs`; `look` in `sheet/src/beside.rs` for the tabs; `mouth` in `sheet/src/checks.rs` for the level and the text.
