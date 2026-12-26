## #188 - A piece missed in line with the top of the part gets the warning too

This adds to [186-missed-piece-in-one-cut.md](186-missed-piece-in-one-cut.md). Its rules, its level and its text stay as they are.

**Decided.**

1. *A loop of the path is looked at both ways round.* Where a cut comes back to its own path to within half a kerf, and goes on for more than a kerf before or after that loop, the loop can be gone round the other way for the same kerf. The loop must go round the part that came out: its area is that of the part or more. A loop at a lip of the notch is not turned, because its slug tells that it is one. Another leg of the path is looked for on both sides of the cut across the mouth (rule 1 of #186 looks at the inside only): in a turned path the slug of a loop is on the other side. The rules of #186 are asked for that path too. When the notch is cut first, then the plate, and the top goes on over the mouth and stops short, this is the path of #186.
2. *Only what is in a notch counts there*: the warning `open-cut`, the note for a gap within `--tabs`, and a place of `--may-stay`. The other findings are still read from the path as it is programmed. One piece of metal is said once.
3. *At most four loops of a cut are turned*, the longest ones, for the time.
4. *Two missed pieces stay without a message.* `docs/sheet.md` names them:
   - a piece whose whole side at the mouth is forgotten: that is the path of an open notch;
   - a piece that is hardly wider than the gap that holds it: that is the path of a right, narrow slot with a short lead from its scrap. A warning there would come with such right slots too.

**Why.** The rules of #186 look at one run of the path between two near places. Here the piece lies along two runs, the notch and the end of the path, with the way round the plate between them. To turn the loop needs no new rule, and a contour gets the same answer in both directions.

**Compared with `main`.** 8,400 made-up programs on plasma (kerf 1 and 1.5), laser (0.2) and waterjet (0.8), turned and mirrored, 1,200 of each kind:

| Kind | Warning that `main` does not give | Refused now, not on `main` | Passes now, not on `main` |
|---|---|---|---|
| Missed in line, 2.5 kerfs or more wider than the gap | 1,191 | 0 | 0 |
| The piece comes out | 0 | 0 | 0 |
| Missed in line, 0.5 to 7.5 kerfs wider than the gap | 639 | 0 | 0 |
| Open notch, a straight lead | 16 | 0 | 0 |
| Open notch, a lead with a corner | 9 | 0 | 0 |
| Open notch, an overcut over the mouth | 130 | 0 | 0 |
| Open notch, loops of 4 to 72 degrees at its lips | 0 | 0 | 0 |

- In the third row, 0 of 398 pieces are named up to about 1.7 kerfs wider than the gap, 148 of 311 from there to about 3.2, and all 491 above that.
- The plasma, laser and waterjet programs of the repository have the same findings as before.

**Dropped.**

- A rule of its own for a piece along two runs of the path: it would have to repeat each exception of #186.
- A shorter look back along the cut across the mouth, to name the narrow pieces: see point 4.

**Can be wrong.** *A right part gets the warning*: an open notch that is cut first, with an overcut or a lead that goes over the mouth to within 5 kerfs of the other side. The program passes, as in #186.

**Cost to change.** `sheet/src/gap/turned.rs`, `Trail::turned` in `sheet/src/trail.rs`, `behind` in `sheet/src/gap/mouth.rs`, and its use in `look` in `sheet/src/beside.rs`.
