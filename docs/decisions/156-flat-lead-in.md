## #156 - Flat lead-ins, text after the end, and stops on plasma in sheet-sim

**Decided.** A cut that goes on in a part that it let go itself stays the error `cut-after-drop`, unless all of these are true. Then it only ends the edge of the part beside a flat lead-in, and it passes.

1. **The contour closes exactly.** The path comes back to the end of an earlier move, within a fiftieth of the kerf (programs round their numbers). A last side that is too low never does that at the start that it missed.
2. **Only the last move of the lead-in is near the contour.** Each place where a move of the lead-in starts is two kerfs or more from the contour. A side that the last side missed by less is a side and no lead-in.
3. **The contour comes near itself nowhere else**, and it closes from another direction. So a last side that runs under the first one and back to the start is an error.
4. **No other place of the path is in the contour.** The kerf of a path that stays out of a closed contour takes nothing from the part in it that the contour does not take. This is the test that the issue asks for (the part is the one that the closed contour alone gives), with no grid.
5. **Each part that comes free is in such a contour.** Two contours in one cut are each judged so.

It is not silent: the note `flat-lead-in` names the place where the contour closes. When the lead-in has a corner and ends in a straight piece, it is a warning, because that piece can also be a first side.

6. **A bent lead-in whose corner is within two kerfs of the contour stays refused.** Its path is, move for move, that of a short first side with a last side that is too low. Nothing in the program tells the two apart.
7. **Leads that cross and part a piece of their own** are the warning `leads-cross`, when the piece is under a quarter of the contour and only leads are at its edge.
8. **A cut that starts and ends at an inner corner of its part** gets the note `start-in-notch`. A plate with a V notch and a plate whose last side is not cut to its end are the same path, so an error would refuse a right program.
9. **Text after M2 or M30** is the error `after-end` on `tormach-plasma` and `waterjet-iso` too (NIST RS274NGC v3 p.39; Tormach UM10770 p.112). On plasma an uncalled subprogram there is a warning: the manual says that subprograms can stand below the end. It ends at the `endsub` with its name or at an M99, as in `gcode-sim`; one with no end is the error, because the text below it can be a program.
10. **`tormach-plasma`:** a G1, G2 or G3 with no F in G93 is the error `inverse-time` (UM10770 p.140). M6 in a cut is the warning `stop-with-torch-on`: without a tool changer the program waits there (p.145). M0 and M1 are the same (p.143). No page says that the torch goes out, so it is no error and no silence.

**Why.** Three earlier versions told a lead-in from a side by angles and lengths, and each let a wrong program pass ([25-laser-waterjet.md](25-laser-waterjet.md)). Here the exact place where the contour closes does it. All wrong programs of `sheet/tests/last_side.rs` and `sheet/tests/starts.rs` stay errors, and `sheet/tests/flat_lead.rs` has more. Two tests held that right programs with a flat lead-in are refused; they changed with this decision (one in `last_side.rs` is gone, one in `starts.rs` now wants a pass).

**What can still pass.** A program whose last side is wrong and yet comes back exactly to the end of a move, from a corner that is two kerfs or more off. It gives the warning of item 6's kind (`flat-lead-in`), not a clean pass, when the lead-in ends in a straight piece after a corner.

**Dropped.** An area under which cutting on is no error: a wedge at a right arc of 50 kerfs is larger than the strip of some wrong last sides.

**Cost to change.** The rules are `sheet/src/contour.rs`; the texts after the end and the stops are `sheet/src/read/end.rs`.
