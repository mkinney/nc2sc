## #186 - A piece missed in a notch is an error in one cut too

This extends rule 1 of [183-metal-left-in-a-notch.md](183-metal-left-in-a-notch.md) to a cut that goes round the piece and the part in one go.

**Decided.**

1. *It is the error `not-closed`, as in two cuts, when the cut goes across the mouth of the notch and stops short.* All of these must be true after the last cut:
   - the two near places of the path have the shape of a missed end (the rules of [96-rebuild-limits.md](96-rebuild-limits.md));
   - at least three quarters of the metal along the inside of the path, between the two places, is one piece that hangs on the sheet;
   - at least three quarters of the metal along the outside is one part that came out, or that same held piece, and the held piece is there for more than one kerf;
   - there the held piece is on both sides of the path, for more than half a kerf without a break: the cut goes across the mouth. A place at the inside that lies behind another leg of the path does not count;
   - the same cut goes on along that part for more than 5 kerfs outside of the two places.
2. *The warning `open-cut` in place of the error* in two cases:
   - a gap that is nearly as wide as the piece, as for a missed part in a chain (rule 5 of [155-open-sides.md](155-open-sides.md));
   - a cut across the mouth that is not in line with the gap, to 10 degrees, in the kerf nearest to the gap. A side that stops short goes straight on to the lip. A flat lead-in or lead-out over the mouth of a right, open notch passes the near lip at its side.
3. *`--may-stay` allows it for one place*, as in two cuts. Each notch is named on its own, as in #182.
4. *An open notch gets no finding*, also with a narrow mouth or with corner loops at its lips. The part is along all of its outside, or a loop goes through the sheet there and has its own slug on its inside. So no cut goes across the mouth.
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

Of the 46, 22 have a warning for their leads. The numbers for the missed pieces are the same with the condition for the two sides in rule 1 (the sweep was run again at `9ab3e2d`).

- That first version looked at the outside only, so it took the loops at the lips of a right, open notch for a cut across the mouth. The condition for the two sides in rule 1 was added for that. It lost no missed piece in the comparison in the pull request (#187).
- A right open notch with a flat lead over its mouth got the error too. Here the two cannot be told apart in each case, and then the warning is better than to refuse a right program. The limit of 10 degrees gave no error for 500 random right leads, lines and arcs. Of 250 missed pieces whose side at the mouth is an arc, 42 get only the warning. All 750 with a straight side and a lead that is not an arc keep the error.

**Dropped.**

- A finding for each notch with a narrow mouth: a right part with such a notch is common, and nothing in its path says that a piece is missed.
- No area rule at all: a lead in a slug would be named again (#121).
- A longer run on both sides (1.25 kerfs) in place of the look for another leg of the path: it lost missed pieces that are hardly wider than their gap, and still refused right loops with a slant of 6 degrees.
- The warning `open-cut` for a run between two limits: right loops with a flat slant or a sharp tip got it.
- A limit of 15 degrees for the gap that is in line: 13 of 250 right leads that are arcs got the error.

**Can be wrong without notice, or with the warning only.** A piece whose whole side at the mouth is forgotten: the path is that of an open notch. A cut across the mouth of less than one kerf. A gap that is too wide for the piece by the rules of the shape. So most pieces that are less than two kerfs wider than their gap have no message: 190 of 500 random pieces of 3 to 9 kerfs, and none of the 190 is more than 3.3 kerfs wider than its gap. The other way round: a right open notch whose lips are thinner than the kerf gets the error, because the cut takes the lips away and leaves a cut across the mouth. `--may-stay` allows it.

**Cost to change.** `across_mouth` in `sheet/src/gap/mouth.rs`; `look` in `sheet/src/beside.rs` for the tabs.
