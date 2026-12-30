## #190 - A piece missed in line is named also when the same cut goes round a larger part

This adds to [188-missed-piece-in-line.md](188-missed-piece-in-line.md). Its warning, its level and its text stay as they are.

**Decided.**

1. *A loop is compared with the parts that lie along it.* Rule 1 of #188 turned a loop only when it had the area of the largest part of the whole cut. A larger part elsewhere in the cut then hid the missed piece. Now a loop is turned too when
   - one piece that this cut let go lies along half of its inside or more, and
   - it is no loop at a corner. At a corner one part, larger than the loop, lies along the path just before the loop and also just after it (3 kerfs each way).
2. *The loops that #188 turns are still turned, in the same way.* So no warning of `main` goes away.
3. *Loops that do not overlap are turned together, in one path.* There are at most four such paths, beside the four of #188. A long row of plates in one cut has all of its missed pieces named.
4. *The strip between two parts is no notch.* In the paths of rule 3 a place counts only when no two parts lie at its two ends. A slug of up to 5 by 5 kerfs there is no part.
5. *The box in the text goes round the metal that stays.* Where a turned path runs back over itself along a side of the part, that stretch does not count for the box.
6. (The first of the two is changed by [220-crossing-leads.md](220-crossing-leads.md): the piece is named now.) *Two more limits are named* in `docs/sheet.md`. `main` has both. The metal at the piece is then no longer the sheet, and the rules ask for that:
   - the link to the next part, or the lead-out, crosses the lead-in over the mouth, at any height, and cuts a slug off there. The piece is not named. When another contour in the same cut closes, `leads-cross` can come, which names the slug and not the piece; it is missing when the lead-in starts at the height of the link. A plate that is alone in its cut has no message at all, and the program passes (#196; the missing message is #220);
   - the skeleton that holds the piece is cut off itself, for example by a part only a kerf away.

**Why.** The area was there to leave the small loops at the lips of a notch alone. The part at such a corner tells the same, and does not depend on what else is in the cut.

**Compared with `main`.** 1,330 made-up programs on plasma (kerf 1 and 1.5), laser (0.2) and waterjet (0.8), turned and mirrored, most with one or two more parts of 0.6 to 2 times the plate's size in the same cut:

| Kind, 190 of each | Named by `main` | Named now | Refused now, not on `main` | Passes now, not on `main` |
|---|---|---|---|---|
| Missed in line | 57 | 176 | 0 | 0 |
| The piece comes out | 0 | 0 | 0 | 0 |
| Open notch | 0 | 0 | 0 | 0 |
| Open notch, an overcut over the mouth | 0 | 2 | 0 | 0 |
| Open notch, a lead with a corner | 3 | 35 | 0 | 0 |
| Open notch cut first, loops at its lips | 15 | 15 | 0 | 0 |
| Open notch cut last, loops at its lips | 56 | 59 | 0 | 0 |

- No message of `main` is gone.
- Of the 14 missed pieces with no name, 9 are in programs that are refused for another reason, and 5 are the second limit of rule 6.
- 37 right notches have a new warning. For 36 of them `main` gives such a warning too when the other parts are a quarter of the size: a lead, a link or an overcut comes near the other lip, as in #186. The last one is in a program that `main` refuses.
- The stored programs of the repository on the five controls of `sheet-sim`: see the pull request.

**Dropped.** To compare with all parts along the loop, on both sides: a larger part that shares a cut with the plate would hide the piece again.

**Can be wrong.** *A right part gets the warning* when the link to the next part goes over the mouth of its open notch within 5 kerfs of the other lip. The program passes, as in #186.

*A right part with no notch gets it too* (#196): the part has a small loop at an outer corner, and a link to or from another part of the same cut, or the plate's own lead-in or lead-out, passes up to 5 kerfs beside that loop. No other part is needed for it. The strip of the sheet between the two reads as metal in a notch. The program passes.

**Cost to change.** `turned`, `round_its_part`, `between_parts` and `no_spurs` in `sheet/src/gap/turned.rs`; their use in `look` in `sheet/src/beside.rs` and in `bridge` in `sheet/src/gap.rs`.
