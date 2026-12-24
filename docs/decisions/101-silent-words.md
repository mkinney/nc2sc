## #101, #108, #109, #110 - Words that were dropped, or read as a move, in silence

**Decided.** A word that gcode-sim does not use as the control does is an error, or a warning where no cut depends on it. The pages are those of the claims in `data/ncfacts`; the manuals were not opened again for this.

| Block | Result | Fact |
|---|---|---|
| G54.1 to G59.9 that the control does not have | error | LinuxCNC has G59.1 to G59.3 (p.954), PathPilot these and G54.1 (KB 1100MX p.13). No fact names G54.1 on Centroid and Haas |
| P of a work offset missing, not whole or out of range | error | PathPilot P1 to P500 (p.13), FANUC G54.1 P1 to P300 (D74F-0210 p.106), Centroid G54 P1 to P12 (p.253) |
| FANUC G54.1 P49 to P300; FANUC G54 with a P | warning | 48 or 300 sets, by option (p.106); no fact for G54 P |
| A feed move, or G53 with G1, with no F in G93 | error; a warning on FANUC, Centroid and Mazak | LinuxCNC p.975, PathPilot p.15, Haas p.420, Mach3 p.136, Mach4 p.54. No fact for the other three. G53 on Centroid is a rapid (p.252) |
| A canned cycle in G93 on LinuxCNC and PathPilot | error | p.963, KB 1100MX p.16 |
| T that is not whole from zero up | error, and no tool is known | below zero: LinuxCNC p.996, PathPilot p.22. Not whole: our choice, on every control |
| M61 with no whole Q from zero up | error, and no tool is known | LinuxCNC p.982, PathPilot p.21 |
| An arc with R and a centre that give two arcs | error | Haas uses the centre (Workbook p.41), Mazak the R (p.52, so no error there); no fact for the others |
| The same, when both give one arc | warning; on Haas the arc of the centre is cut, on the others that of the R | the cut is the same either way |
| The same, when only the rounding of the words is between the two (a half circle) | warning with the distance in mm; the same arcs are cut | an R arc near a half circle moves far with the rounding of its end (LinuxCNC p.937) |
| R beside a centre word under a scaling (G51 with a factor that is not 1) | error; not on Mazak | the scaling changes the gap between the two arcs, and a program needs only one of the words |
| R, I, J or K on a G0 or G1; R on a G53, G28 or G30 | error | a corner word on Haas (p.246, p.357) and FANUC (p.131); no fact for the others |
| G2 or G3 with R or P, no end and no centre | error | LinuxCNC p.937, PathPilot p.6, Haas p.359, FANUC p.101, Centroid p.242 |
| The same, with another code beside it | error, but where that code takes the word on this control: R of M19 on LinuxCNC, PathPilot and Haas; R of G5.1 and G8 on FANUC (B-64694EN-2/01 p.208); P of the G and M codes that the facts name (the P of G54 on Centroid only) | LinuxCNC p.980 to p.982 and p.987, PathPilot p.7 and p.21, Centroid p.228 and p.285 to p.301, Haas p.472 to p.496. No fact gives M19 an R on FANUC and Centroid |
| X, Y or Z beside G5.1 or G43.1 | error, and no move | no fact says that it is a move |
| G43.1 Z on LinuxCNC and PathPilot | warning, and no move | it is the new length offset (LinuxCNC p.952). X or Y, or a motion beside it, is an error, also one with no axis word (a full circle, G33.1) |
| The place after a count of 0 on FANUC, Mach3 and Mach4 | kept on each axis where the block names the place of the tool, in the same work offset; else not known, and a move below the top of the stock or the fixtures that needs it is an error, the cycle block too | no fact says if the tool goes to the X and Y |
| G91 with a count of 0 and an X or Y that is not zero, from a place that is not known | error, on Haas too | how far the tool goes is not known, so the travel cannot be checked |
| The same, with `--travel` | the X and Y of the block are checked as a place where the tool goes, with a note | the tool may go there, so a place out of the travel is an error |
| M66 with L, or with the Q of a peck cycle, in the block of a hole | error on LinuxCNC, PathPilot and FANUC | both can own the word (LinuxCNC p.982). M66 has no L on Haas (p.480) |
| Mach3 and Mach4: M61, M72 | error | no fact names them |
| Mach3 and Mach4: G8, G61.1, G103, G187 | warning | no fact names them, and gcode-sim takes them to move nothing |
| G53 with no G0 or G1 in force | error on Mach3, warning on Mach4 | Mach3 p.128; no fact for Mach4 |
| Haas: a G41 or G42 lead-in with G0 | warning | Workbook p.73 takes G0 or G1; 96-8210 p.256 names G1 only |

- **The repeat count itself** (which word, which numbers) is decided in [112-codes-in-one-block.md](112-codes-in-one-block.md), which came first.
- **This replaces three points of #112.** (1) G54.1 on Haas and Centroid is an error, as #101 asks; #112 left it read as on FANUC. (2) After `X20. K0`, `G80` on FANUC, a move that leaves out X does not start from where the tool was: that place is not known. (3) After `X20. K0`, `G0`, the next cycle needs its own X: #112 took the X before the K0.
- **"One arc"** means that the middle points and the two radii differ by no more than LinuxCNC's limits for the radii of an arc (`LCNC_RADIUS`, p.934), or by no more than the rounding explains. A centre with the end at the angle of the start is a full circle, as where the arc is cut, and an R is not.
- **The rounding** is half of 0.001 mm, or of 0.0001 in, on the start, the end and the R: our choice. The end and the R are moved by it, and the middle of the R arc may be as far off as that moves it. For a half circle of R5 this is about 0.1 mm. LinuxCNC's manual warns of R arcs near a half and near a full circle (p.937). Over 345 degrees there is no allowance, because the rounding can turn the whole arc about its start.
- **Words that #113 has** ([113-silent-words.md](113-silent-words.md)) follow its rules: the centre word across the plane of an arc (K in G17), X, Y and Z beside G50.1, and I, J and K beside G4, G28, G30, G53 and G50.1.
- **A count of 0 at another X or Y.** Above the stock and the fixtures it does not matter where a move starts, so nothing is reported there. Below, the move is an error and is not cut: before, it came down at its end, and a rapid through a wall passed. In polar coordinates a radius or an angle that such a block changes is not known afterwards.
- **The coordinate limit** (#35) holds for the programmed end of a compensated move, not only for the tool centre.

**Why.** Each case passed with no message, and most of them changed or lost a cut. An unknown reading is refused, because a pass would prove nothing. A warning is used only when the simulated path does not depend on the answer (the feed in G93), or when an option or two manuals decide.

**Dropped.**
- *An error for R beside I and J that agree.* The cut is the same whichever word the control uses.
- *An error for each half circle whose R and centre are over the limit apart.* Rounding to 0.001 mm alone does that, and the same arc passes with either word alone.
- *Corner rounding for R on a Haas G1.* It needs the next move, and is a feature of its own.
- *An error for the Haas G0 lead-in.* One manual allows it. A person has to read both pages again (#108).
- *Comparing R and the centre at the size that is cut.* A rare form: an error says so, and the simulator learns nothing new.
- *Making X and Y unknown after each count of 0.* It refused the ordinary use, the data stored where the tool is and then a list of holes.
- *R alone in a canned cycle* (#101, third case). It is fixed with #98.

**Cost to change.** One rule each in `src/offsets.rs`, `src/inverse_time.rs`, `src/repeat.rs`, `src/two_centres.rs` and `src/own_words.rs`, with `tests/own_words.rs`, `tests/two_centres.rs`, `tests/repeats.rs` and `tests/cutter_comp_limits.rs`. A new fact changes one arm.
