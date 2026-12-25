## #156 - Flat lead-ins, text after the end, and stops on plasma in sheet-sim

**Decided.** A cut that goes on in a part that it let go itself stays the error `cut-after-drop`, unless all of these are true. Then it only ends the edge of the part beside a flat lead-in, and it passes.

1. **The contour closes exactly.** The path comes back to the end of an earlier move, within a fiftieth of the kerf (programs round their numbers). A last side that is too low does not do that itself, but its lead-out can: rule 6.
2. **Only the last move of the lead-in is near the contour.** Each place where a move of the lead-in starts is two kerfs or more from the contour. A side that the last side missed by less is a side and no lead-in.
3. **The contour comes near itself nowhere else**, and it closes from another direction. So a last side that runs under the first one and back to the start is an error.
4. **No other place of the path is in the contour.** The kerf of a path that stays out of a closed contour takes nothing from the part in it that the contour does not take. This is the test that the issue asks for (the part is the one that the closed contour alone gives), with no grid.
5. **Each part that comes free is in such a contour.** Two contours in one cut are each judged so. When a different part of the same cut stays on the sheet (`not-closed` or `open-cut` as a warning), the cut is not excused.
6. (Stricter since [183-metal-left-in-a-notch.md](183-metal-left-in-a-notch.md): a small bend on the two sides that meet there and a step of up to 5 kerfs anywhere are errors too.) **The contour has no step beside the place where it closes.** No corner of it (more than 10 degrees) is within 8 kerfs of that place. Along the two sides that meet there, and for at least 20 kerfs, it turns one way only (to 0.1 degrees, for rounded numbers). A corner in the place itself is no step.

It is not silent: the note `flat-lead-in` names the place where the contour closes. When the lead-in has a corner and ends in a straight piece, it is a warning, because that piece can also be a first side.

7. (Changed by [183-metal-left-in-a-notch.md](183-metal-left-in-a-notch.md): each bent, flat lead-in stays refused, and no warning is left.) **A bent lead-in whose corner is within two kerfs of the contour stays refused.** Its path is, move for move, that of a short first side with a last side that is too low. Nothing in the program tells the two apart.
8. **Leads that cross and part a piece of their own** are the warning `leads-cross`, when the piece is under a quarter of the contour and only leads are at its edge.
9. **A cut that starts and ends at an inner corner of its part** gets the note `start-in-notch`. A plate with a V notch and a plate whose last side is not cut to its end are the same path, so an error would refuse a right program.
10. **Text after M2 or M30** is the error `after-end` on `tormach-plasma` and `waterjet-iso` too (NIST RS274NGC v3 p.39; Tormach UM10770 p.112). On plasma an uncalled subprogram there is a warning: the manual says that subprograms can stand below the end. It ends at the `endsub` with its name or at an M99, as in `gcode-sim`; one with no end is the error, because the text below it can be a program.
11. **`tormach-plasma`:** a G1, G2 or G3 with no F in G93 is the error `inverse-time` (UM10770 p.140). M6 in a cut is the warning `stop-with-torch-on`: without a tool changer the program waits there (p.145). M0 and M1 are the same (p.143). No page says that the torch goes out, so it is no error and no silence.

**Why.** Three earlier versions told a lead-in from a side by angles and lengths, and each let a wrong program pass ([25-laser-waterjet.md](25-laser-waterjet.md)). Here the exact place where the contour closes does it. All wrong programs of `sheet/tests/last_side.rs` and `sheet/tests/starts.rs` stay errors, and `sheet/tests/flat_lead.rs` has more. Two tests held that right programs with a flat lead-in are refused; they changed with this decision (one in `last_side.rs` is gone, one in `starts.rs` now wants a pass).

**What can still pass.** A program whose last side is wrong and yet comes back exactly to the end of a move, from a corner that is two kerfs or more off. It gives the warning of item 7's kind (`flat-lead-in`), not a clean pass, when the lead-in ends in a straight piece after a corner. A last side that slants over its whole length, from its corner to the start, is a side of the part: nothing in the path says that it was meant to be level.

**Rule 6 came from a comparison with 0.2.0.** Before it, `Y14.85`, `X10.`, `Y18.` as the end of a contour that starts at `X10. Y15.` passed with a note: the last side is 0.15 mm too low, and the lead-out goes up exactly through the start. 0.2.0 refuses it. In 15,000 random programs made right or wrong on purpose, 429 wrong ones that 0.2.0 refuses passed, 150 of them with only a note. With rule 6 and the last sentence of rule 5 none does, in 42,000. The price: a right contour with a flat lead-in that starts within 8 kerfs of a corner stays refused, as in 0.2.0.

**Dropped.** An area under which cutting on is no error: a wedge at a right arc of 50 kerfs is larger than the strip of some wrong last sides.

**Cost to change.** The rules are `sheet/src/contour.rs`; the texts after the end and the stops are `sheet/src/read/end.rs`.
