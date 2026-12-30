## #220 - A missed piece under leads that cross is named

This adds to [190-missed-piece-beside-a-larger-part.md](190-missed-piece-beside-a-larger-part.md) and takes away the first limit of its rule 6. The warning, its level and its text stay as they are.

**Decided.**

1. *What the leads cut off where they cross counts as the sheet.* When the path after a loop comes back over the path before it, the two close a line. The slug in that line, and the kerf of the leads there, are read as the metal that they were cut from. So a program gets the same `open-cut` with and without the crossing.
2. *A part is no slug.* When the way out goes round a contour of its own before it comes back, nothing in the line is read so.
3. *Both leads go on past the crossing for more than a kerf.* A loop at a lip of a right, open notch ends on the lead-in, and must have no warning. A missed piece with such a path still has no message; `docs/sheet.md` says so.
4. `leads-cross` stays as it is. It names the slug, and the new warning names the piece.

**Why.** The rule for a missed piece looks for the sheet on the outer side of the cut over the mouth. The crossing leads part that metal from the sheet, so the piece stayed on the sheet, the program passed, and nothing was said.

**Compared with `main`.** 3,300 made-up programs on plasma (kerf 1 and 1.5) and laser (0.4), each way round and mirrored, with notches of 8, 14 and 24 mm, gaps of 2 to 4.8 kerfs, and crossings 1.2 to 9 kerfs above the mouth:

| Kind, 300 of each | Named by `main` | Named now |
|---|---|---|
| Missed, the lead-out crosses | 0 | 294 |
| Missed, the lead-out is one slanted line that crosses | 16 | 249 |
| Missed, the link to the next part crosses | 0 | 294 |
| Missed, nothing crosses | 300 | 300 |
| The piece comes out, the lead-out or the link crosses (2 kinds) | 0 | 0 |
| Open notch, the top stops at the lip | 0 | 0 |
| Open notch, a loop at the lip | 0 | 0 |
| Open notch, a lead over the mouth, then a link that crosses | 0 | 9 |
| Open notch, a loop at the lip, then a link that crosses | 0 | 48 |
| No notch, the leads cross | 0 | 0 |

No program is refused that `main` passes, or the other way round, and no other message changed. Most of the slanted ones with no name cross within a kerf of the pierce (rule 3).

**Dropped.** *Only the warning `leads-cross` for a plate alone.* It does not say that a piece is missed. *To count the slug and not the kerf:* a slug that is hardly more than kerf then hides the piece (45 of 300 missed pieces, not 6).

**Can be wrong.** A right, open notch gets the warning when its lead or link goes over the mouth to within 5 kerfs of the other lip and then crosses the lead-in. That is the limit of #186, and the program passes. In a narrow notch (up to about 8 kerfs) the warning can come with a crossing where it does not come without one, because the kerf of the leads counts as sheet.

**Cost to change.** `sheet/src/gap/slug.rs`, its call in `turned` in `sheet/src/gap/turned.rs`, and `Path::read` in `look` in `sheet/src/beside.rs`.
