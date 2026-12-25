## #182 - Metal that a cut leaves in a notch is an error, and the user can say for one place that it may stay

**Decided** ([the issue](https://github.com/mkinney/nc2sc/issues/182)): a program that 0.2.0 refuses must not pass with a warning. This replaces rule 1 of [155-open-sides.md](155-open-sides.md), where such metal was the warning `open-cut`.

1. *Metal that a cut leaves in a notch of a part that came out is the error `not-closed` again.* How it is recognised does not change (the three conditions of rule 1 of #155). As in 0.2.0, it is a warning when the same cut parts a piece all the same.
2. *The text says what is left behind and where:* the box round it, the width and the place of the metal that holds it, and a place to give for rule 3.
3. *`--may-stay x,y` says that the metal at this place may stay.* Then it is the warning `open-cut`, which still says that a wanted piece does not come out. All of these must be true:
   - the place is in metal that still hangs on the sheet, inside of the path between the two sides of the gap;
   - it is such metal in a notch. A part that is missed on its own, or a tongue with no part round it, stays an error;
   - of two outlines round the place only the smaller one is excused.
4. *One place is for one notch.* The option can be given more than once. Each notch that a cut leaves has its own finding, also two of them in one cut.
5. *A place that excuses nothing is the warning `may-stay`,* so that a wrong number, or an option that is left over from an older program, is seen.
6. A wire EDM control refuses the option, like `--tabs`.

**Why.** The scrap tongue of a right part and a wanted piece that was missed at the mouth of its notch are the same path, so the program cannot tell them apart. Only the user can.

`main` had two more cases of this. When a lead comes back to the path beside such metal, 0.2.0 gives the error and `main` the warning that a side can be missing. When the cut also parts a slug, 0.2.0 gives a warning and `main` said nothing. Both are as in 0.2.0 again, with the new text.

A tab on purpose in the mouth of a notch still passes with `--tabs`, and the text names that too.

**Dropped.**

- An option for the whole plate (`--allow-scrap`): it would also excuse the next missed piece.
- The number of a cut instead of a place: it changes when a cut is added before it, and one cut can leave metal in two notches.

**Can be wrong without notice.** Nothing new. When the user names a place in a piece that is wanted, the program passes with the warning.

**Stays an error with the option too:** a missed piece whose side across the mouth is more than a quarter of its outline. It does not count as metal in a notch, because too much of its edge lies on the sheet. The scrap tongue of a right part has no cut across the mouth.

**Compared with 0.2.0** (no `--may-stay` given): 30,000 random programs, more than half of them with notches, the cutting fixtures, and every program that the tests of `sheet-sim` run. No program with the error `not-closed` in 0.2.0 passes. What passes and did not before is only the flat lead-ins of #156.

**Not changed:** right contours with a flat lead-in, which 0.2.0 refuses and which pass since [#156](156-flat-lead-in.md). Its limits are in that file.

**Cost to change.** `sheet/src/stays.rs`, `scrap_stays` in `sheet/src/gap.rs`, and the ends of a cut in `sheet/src/beside.rs`.
