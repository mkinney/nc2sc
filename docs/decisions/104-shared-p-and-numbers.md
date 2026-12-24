## #104 - One P for two codes, and numbers that are not whole: what was left

The five cases of the issue, as they are written there, were fixed with #98 ([98-cycle-blocks.md](98-cycle-blocks.md)), #112 ([112-codes-in-one-block.md](112-codes-in-one-block.md)) and #101 ([101-silent-words.md](101-silent-words.md)). The same faults in other codes still passed in silence. The pages are those of the claims in `data/ncfacts`; the manuals were not opened again for this.

**Decided.**

| Block | Result | Fact |
|---|---|---|
| The P of an arc on LinuxCNC and PathPilot is not a whole number from 1 up | error (`arc-turns`) | LinuxCNC p.933. No fact for PathPilot: our choice. Before, `P1.5` was cut as two turns |
| One P for the turns of an arc and G4, G64 or an M code that takes a P | error (`arc-turns`), but for P1, which is the same path | no fact says which code takes it |
| One P for G54.1 and an M code that takes a P, or FANUC G8 | error (`work-offset`), and the report names no number, as with G4 | M codes: PathPilot KB 1100MX p.21, Mach4 p.84 and p.85. G8: D74F-0210-PB11/02.1 p.145 |
| The same for the P of G59 on Mach3 and Mach4 | error (`work-offset`) | Mach3 p.128, Mach4 p.45 |
| One P for G54.1 and G64 on PathPilot | warning (`shared-word`); it is taken for G54.1 | both take one (KB 1100MX p.13), but a G64 alone is an ordinary block |
| One P for two other codes: G4, G30, G64, FANUC G8, Haas G103 and G187, a cycle that dwells (also one in force, when the block drills), an M code that takes a P | warning (`shared-word`) | the pages are in `src/shared_p.rs`. No simulated cut depends on it |
| Centroid: a P from 1 to 12 beside G54 and G4, G76, G82 or G89 | warning (`work-offset`), an error with a travel as before | p.244, p.253, p.265, p.272 |
| The P of G54.1 on Mach4 and of G59 on Mach3 and Mach4 | the text is read, so `P2.00000000000000001` is an error | as on the other controls (#112) |
| H beside G43 or G44 that is below zero or not whole | error (`length-offset`) | LinuxCNC p.952, PathPilot KB 1100MX p.12. Our choice on the others, as for T (#101) |
| P beside G30 that is not a whole number from 1 up; on FANUC and Mach4 also one that is not 2, 3 or 4 | error (`machine-move`) | FANUC D74F-0210-PB11/02.1 p.153, Mach4 p.37, Centroid p.247 (P1 is G28). Our choice on the others |
| R beside G4 with no cycle in force, or with the X time of Mach4 also under a cycle | error (`word-not-read`) | no fact gives a dwell an R |
| grblHAL: G2 or G3 beside G28 or G30 | error (`motion-codes`), as on the other controls | no fact says which code takes the axis words |

`shared-word` is a new rule id in the JSON report. No old one changes.

**Why.** Each block passed with no message on main (516752b). An error stands where the path, the place or the length of the tool depends on the answer. A warning stands where only a time, an output or a tolerance does.

**Dropped.**
- *An error for each shared P.* `G4 G82 ... P1` cuts the same hole whichever code takes the P.
- *M7, M8 and other codes with an optional P as takers of it.* `G4 P2. M8` and `G54.1 P2 M8` are ordinary blocks.
- *A finding for `G54.1 P2 X5.` under a G82 in force.* It is an ordinary block for the next fixture; the P is that of G54.1, as in point 6 of [98-cycle-blocks.md](98-cycle-blocks.md).

**Not covered.** A whole P beside G30 on a control whose facts give G30 no P, and a P beside G54 to G59 on a control that has none there, still give no message.

**Cost to change.** Small: one function for each rule in `src/shared_p.rs`, with `tests/shared_p.rs`. A new fact changes one arm.
