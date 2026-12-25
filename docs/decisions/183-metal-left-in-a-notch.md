## #183 - What 0.2.0 refuses stays refused in sheet-sim, and `--may-stay` for scrap in one notch

This changes rule 1 of [155-open-sides.md](155-open-sides.md) and rules 6 and 7 of [156-flat-lead-in.md](156-flat-lead-in.md).

**Decided.** A program that 0.2.0 refuses must not pass with a warning. A right contour with a flat lead-in that nothing in its path makes doubtful still passes with a note (#156).

1. *Metal that stays in a notch is the error `not-closed`, unless the user says that it may stay.* The text gives the box round the metal that is left behind, and the place and width of the bridge that holds it. In a cut that also parts a piece it is the warning `not-closed`, as in 0.2.0.
2. *`--may-stay <x>,<y>` allows it for one place.* The place is in the scrap that may stay. The finding is then the warning `open-cut`. It is not for the whole plate:
   - the place must be inside of the path between the two near places, on metal that hangs on the sheet, not in a kerf;
   - the metal must be in a notch by the three conditions of rule 1 of [155-open-sides.md](155-open-sides.md). So the option allows no missed part that is not in a notch, and none whose plate did not come out;
   - each other notch, also in the same cut, and the other end of the same cut are still judged;
   - a place that allows nothing is the warning `may-stay`.
3. *A bent, flat lead-in is an error*: one with a corner and then a straight piece at less than 60 degrees to a side that meets it. An arc with no corner, a straight lead-in, or a steep piece passes as before. So point 2 of #156 is not solved.
4. *A small bend in the place where the contour closes is an error* (0.1 to 10 degrees), unless a chord beside it turns as much, as in a round part. A last side that slants over its whole length up to the start has such a bend.
5. *A step of less than 1.5 kerfs in a side is an error*, anywhere in the contour: two corners in a row that turn back and forth. The side can be too low up to there.

Rules 3 to 5 are only asked when the part is loose before its contour closes (`cut-after-drop`).

**Why.**

- The rule at the top comes from the coordinator of the work, in the instructions for the job (2026-12-25), as the answer to the question in the text of #165. No comment on GitHub records it, so there is no link, and it is not recorded as a decision of the owner.
- A right part whose notch keeps a tongue of scrap, and a wanted piece that fills such a notch and is missed at its mouth, leave the same metal. Only the user knows which one it is. The same is true for a bent lead-in and a first side that the last side missed.
- A place is a choice for one notch. When the program changes and the place does not fit any more, the error comes back, with the warning `may-stay`.
- On 47,000 random programs made right or wrong on purpose, none that was made wrong goes from refused by 0.2.0 to passed. Of 2,168 right ones with metal in a notch, `--may-stay` lets 1,514 pass; the other 654 keep an error for a different reason.

**Dropped.**

- A warning for metal in a notch without the word of the user: a wrong program passed.
- An option for the whole plate, or `--tabs` for this: each also allows a missed piece in another place.

**What can still pass.** A last side that is wrong and comes back exactly to the end of the lead-in, at a clear corner of more than 10 degrees with no other corner near. Also a step of 1.5 kerfs or more, or one with rounded corners, more than about 20 kerfs from the start. 0.2.0 refuses these only for their flat lead-in: with a steep one it passes them too.

**What stays refused and is right.** A flat lead-in in a corner of less than 10 degrees, and a contour with such a small step on purpose. With G41 or G42 also one whose lead-out leaves square to the side: the middle of the kerf turns off half a kerf before the start. The error and `docs/sheet.md` say so.

**Cost to change.** `in_notch` and `may_stay` in `sheet/src/gap.rs`, `ends` in `sheet/src/beside.rs`; `has_bent_lead`, `has_no_step` and `has_jog` in `sheet/src/contour.rs`.
