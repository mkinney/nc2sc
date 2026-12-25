## #183 - `sheet-sim` refuses again what 0.2.0 refuses (also #182)

**Decided** (by the owner, 2026-12-25, in #182): a program that 0.2.0 refuses and that can be wrong must not pass with a warning or a note.

1. *Metal left in a notch is the error `not-closed` again.* This replaces rule 1 of [155-open-sides.md](155-open-sides.md). It holds in the same places as in 0.2.0: an end of the cut, or two places of its path, within five kerfs of each other. The text names a place in the metal, the width that holds it, and the option below.
2. *`--scrap-at x,y` says that the metal at one place may stay.* With it the finding is the warning `open-cut`. It works only for metal in the notch of a part that came out (the three conditions of rule 1 of #155), and only when the place is in that metal: inside of the path between the two near places, on the sheet, not in the kerf or in a loose slug. It is given once for each notch. A place that allows nothing is the warning `scrap-at`.
3. *A flat lead-in with a corner before a straight end is the error `cut-after-drop` again*, however far the corner is from the contour. This replaces the warning of [156-flat-lead-in.md](156-flat-lead-in.md). The end counts as flat at less than 45 degrees to a side that meets the contour's start. A steeper one cuts nothing off a loose part.
4. *A side that meets the start and slants is an error.* Behind a flat lead-in, the last and the first side go on into each other at the start, or make a real corner there (20 degrees or more). A smaller corner there, or anywhere on the two sides up to their next real corner, is refused. Rounded numbers are allowed for: 0.0015 mm at each point. An arc is measured by its own direction, not by its chords.
5. *A step anywhere on those two sides is an error*, not only within 20 kerfs of the start. After a corner, a path that takes up its old direction again no more than 3 kerfs beside its old line has a step.

**Why.**

- In each of these, a right program and a wrong one are the same path. Only the user knows which it is, so the program is refused and the user is told what to do: name the scrap, or use a steeper lead-in.
- One place, not a switch for the whole plate: with a switch, a second notch with a missed part in it would pass too.
- 4,500 programs made right or wrong on purpose (plates with flat, bent, arc and steep leads and one fault, notches in one and two cuts), 0.2.0 against this: no wrong one that 0.2.0 refuses passes, none that 0.2.0 passes is refused, and all 339 right ones with a flat lead-in that 0.2.0 refuses still pass.

**The price.** These right programs are refused, as in 0.2.0: a part with a notch until its scrap is named; a contour behind a flat lead-in that has a small corner on a side at its start, also one between the short G1 moves of a curve; and one with a real step of up to 3 kerfs on such a side.

**Can be wrong without notice.** When one single cut goes round the notch and on round the whole plate, a piece that is missed at the mouth passes with no message, in 0.2.0 too: the check does not name metal that is smaller than twice the part that came off beside it. With a steep lead-in nothing of rules 3 to 5 is looked at, as in 0.2.0: a last side that is a little low, or that slants, is then a side of the part. When the contour starts in a real corner, a last side that slants into it is not named. A slant that is as small as the rounding of the numbers is not named either.

**Dropped.** To tell a missed piece from scrap by its size or its shape: both can be any. To let `--tabs` allow the scrap: it is for the whole program.

**Cost to change.** `sheet/src/scrap.rs`, and `is_kink`, `goes_on_beside` and `has_bent_lead` in `sheet/src/contour.rs`.
