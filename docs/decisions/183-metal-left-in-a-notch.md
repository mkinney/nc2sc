## #183 - What 0.2.0 refuses stays refused in sheet-sim, and `--may-stay` for scrap in one notch (also #182)

This changes rule 1 of [155-open-sides.md](155-open-sides.md) and rules 6 and 7 of [156-flat-lead-in.md](156-flat-lead-in.md).

**Decided.** A program that 0.2.0 refuses must not pass with a warning ([#182](https://github.com/mkinney/nc2sc/issues/182)). A right contour with a flat lead-in still passes with a note (#156), but only when nothing in its path can be a slip.

1. *Metal that stays in a notch is the error `not-closed`, unless the user says that it may stay.* The text gives the box round the metal that is left behind, the place and width of the bridge that holds it, and a place to give for rule 2. Each notch has its own finding, also two of them in one cut. In a cut that also parts a piece it is the warning `not-closed`, as in 0.2.0.
2. *`--may-stay <x>,<y>` allows it for one place.* The place is in the scrap that may stay. The finding is then the warning `open-cut`. It is not for the whole plate:
   - the place must be inside of the path between the two near places, on metal that hangs on the sheet, not in a kerf;
   - the metal must be in a notch by the three conditions of rule 1 of [155-open-sides.md](155-open-sides.md). So the option allows no missed part that is not in a notch, and none whose plate did not come out;
   - each other notch, also in the same cut, and the other end of the same cut are still judged;
   - a place that allows nothing is the warning `may-stay`;
   - a wire EDM control refuses the option, like `--tabs`.
3. *A bent, flat lead-in is an error*: one with a corner and then a straight piece at less than 60 degrees to a side that meets it. An arc with no corner, a straight lead-in, or a steep piece passes as before. So point 2 of #156 is not solved.
4. *A small bend is an error* in the place where the contour closes and anywhere on the two sides that meet there: two moves that turn 20 degrees or less into each other, by more than rounded numbers do (0.0015 mm at each point, which is half of 0.0001 inch and a little). An arc is measured by its own direction, not by its chords. A side that slants up to the start, over its whole length or from a place far back, has such a bend.
5. *A step of up to 5 kerfs in a side is an error*, anywhere in the contour: after a corner the path goes on in its old direction, or at less than 80 degrees to it, no more than 5 kerfs beside its old line. The side can be too low up to there. 5 kerfs is the distance at which `not-closed` takes a gap for a missed end.
6. *With G41 or G42 the corners of the program count.* The arc that the control puts round an outside corner is taken back to the corner first. Else it hides a small bend.

Rules 3 to 6 are only asked when the part is loose before its contour closes (`cut-after-drop`).

**Why.**

- The rule at the top is in the text of #182, which an agent wrote. It is not recorded as a decision of the owner.
- A right part whose notch keeps a tongue of scrap, and a wanted piece that fills such a notch and is missed at its mouth, leave the same metal. Only the user knows which one it is. The same is true for a bent lead-in, a slant and a small step: the right and the wrong program are the same path.
- A place is a choice for one notch. When the program changes and the place does not fit any more, the error comes back, with the warning `may-stay`.
- The numbers of the comparison with 0.2.0 are in the pull request, #184.

**Right contours that 0.2.0 refuses and that pass now.** 0.2.0 refuses them only for their flat lead-in. Each single one of the random programs was run in 0.2.0 again with a steep lead-in to the same contour: it passes there, and it gives the same part.

**Dropped.**

- A warning for metal in a notch without the word of the user: a wrong program passed.
- An option for the whole plate, or `--tabs` for this: each also allows a missed piece in another place.
- A step of less than 1.5 kerfs as the limit, and a small bend only in the start itself: the first version of this pull request. Slants from a place far back and larger steps passed.
- An exception for a curve written as short, straight moves: its bends look like the slant.

**What can still pass.**

- A slant or a step that is as small as the rounding of the numbers (the start is less than 0.003 mm off the straight line).
- A last side that is wrong and comes back exactly to the end of the lead-in at a clear corner of more than 20 degrees, with no other corner near, and a step of more than 5 kerfs. 0.2.0 refuses these only for their flat lead-in: with a steep one it passes them too.
- A wrong contour that 0.2.0 passes itself, in a program where it refuses only a right contour with a flat lead-in.

**What stays refused and is right.** Behind a flat lead-in: a contour with a small step or a small chamfer (up to 5 kerfs), one with a corner of 20 degrees or less on a side that meets the start, and one whose curve there is written as short G1 moves. With G41 or G42 also one whose lead-out leaves square to the side: the middle of the kerf turns off half a kerf before the start. The error and `docs/sheet.md` say so. A steeper lead-in avoids all of them.

**Cost to change.** `in_notch` and `may_stay` in `sheet/src/gap.rs`, `ends` in `sheet/src/beside.rs`, `sheet/src/tongue.rs`; `has_bent_lead` in `sheet/src/contour.rs`; `sheet/src/sides.rs`.
