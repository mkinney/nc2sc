## #4 - The Mach3 and Mach4 dialects

**Decided.** Two more controls, `--control mach3` and `--control mach4`. The page numbers are those of the claims in `data/ncfacts/mach3.jsonl` (Using Mach3Mill 1.84) and `data/ncfacts/mach4.jsonl` (Mach4 Mill Programming Guide 1.1).

| Rule | Mach3 | Mach4 |
|---|---|---|
| I/J/K | G90.1 and G91.1 (p.134). Neither stated before the first centre arc: an error | the same (p.52) |
| Arc words | R with I, J or K is an error | the same (p.15), and both end points of the plane are needed (p.15) |
| Units | G20, G21, and also G70 and G71 (p.128) | G20 and G21 |
| Cycles that run | G73, G81 to G86, G88, G89 (p.129 to p.134) | the same, and G74, G84.2 and G84.3 (p.59 to p.75) |
| G98 | the higher of the start level and R (p.136) | the initial level (p.55) |
| Time of G4 | P; none is an error (p.122) | P, X or U; none is an error (p.17) |
| X or U of G4 | no fact: as on the other controls | a time, and another G code in the block is an error (p.17) |
| Work offsets | G54 to G59, and G59 P1 to P254 (p.128); each other one is an error | G54 to G59, G54.1 P1 to P248 and their older names G59 P7 to P254 (p.45, p.29); each other one is an error |
| G93 | each G1, G2 or G3 move needs its own F (p.136); a cycle is an error (p.130) | each feed move, a cycle too, needs its own F (p.54) |
| T beside M6 | this tool (p.140) | a setting decides (p.83): after any T in a block without M6, an error when it is not the tool selected last, also when that one is loaded |
| Comments | also `//`, and % at the start of a line (p.116) | no fact: `//` is an error |

- **Errors on both:** M98, M99 and M47; G76 and G87; a cycle in G91; G10, G51, G52, G68 and G92 (their axis words are no move); G12, G13, G28.1, G31, G32, G65 and G66 (not run, and the axes that they name are not known afterwards); a G90.1 arc without both centre words; P on an arc; G59 P0.
- **A cycle before any G98 or G99** runs as G98, with a warning.
- **Z and R of a cycle** are kept for the later blocks of the same cycle only (Mach3 p.129). An R with no X, Y or Z is kept for the next hole, and is an error: no fact says if the control drills on it.
- **G59 P255 on Mach3** is an error: p.128 gives 254 as the last one, p.90 and p.113 give 255.
- **G73 and G83:** a Q that is not positive is an error in each block of the cycle (Mach3 p.129 and p.131, Mach4 p.57). Mach3 also needs a Q by the first hole (p.129, p.131); no fact says so for Mach4. A Q is taken to hold for the later blocks of the cycle, as Z and R do: no fact says it for Q.
- **A motion that would be left out or added** is an error:
  - G5.1 and G43.1, with or without axis words. No fact names them, and `G5.1 X0 Y0` would run as the motion in force. Our choice.
  - X, Y or Z beside G50.1 (mirror off). The Mach4 facts name G50.1 for the lathe only (Lathe Programming Guide p.27), the Mach3 facts not at all, and none says that its axis words are a move: `G50.1 X0 Y0` would cut, and under a kept G81 `G50.1 X20` would drill. G50.1 alone passes. Our choice.
  - An arc with R or P and no end or centre word (Mach3 p.121, Mach4 p.15). A P that can be the P of G4, G30, G54.1, G59 or an M code is not counted.
  - M66 with L or Q in the block of a hole: they can be those of M66 (Mach4 p.85) or of the cycle. Our choice: no fact says how the control reads the block.
  - An L of a cycle that is below zero or not a whole number. Our choice.
  - G2, G3 or a cycle beside G53 (Mach3 p.128: G53 needs G0 or G1), or beside G28 or G30 (our choice).
- **G41 and G42** are errors (`cutter-comp`), and the path is simulated as programmed. Mach3 takes the diameter from P, or the loaded tool when there is no D (p.126); Mach4 takes the offset from P (p.76). The rules of #1 for the other controls read no P, and are not used here.
- **The arc radius check** has LinuxCNC's limits. No fact gives a number, and the report says so.

**Why.**

- *The arc centre mode.* On Mach3 it is a setting (p.121), and no fact gives the mode at the start on Mach4. The two readings cut different arcs, so a guess could pass a program that gouges. The issue asks for a report; an error is the only one that cannot pass.
- *A cycle in G91.* Mach4 measures Z from R (p.57). No fact for either control says where R is measured from. A wrong R moves the whole hole.
- *The return level.* The other dialects also start in G98. A warning keeps a usual program readable and tells the user what was assumed.
- *G87* is back boring (Mach3 p.133, Mach4 p.72): it goes in beside the hole and cuts upwards. A straight feed to Z is not its cut.
- *G76* on Mach4 moves the tool aside at the bottom before it goes up (p.68). gcode-sim does not make that move, and it can go into a wall, so the cycle is refused.
- *T beside M6 on Mach4.* A program with each T beside its own M6 (`T1 M6`, later `T5 M6`) is read as the control that loads that T: the other setting would have no tool to load at the first M6. Once a T stands in a block without M6, both readings are possible, so from there on a T beside M6 must be the tool selected last. `T2 M6`, `T2`, `T1 M6` is an error: the other setting keeps T2.
- *Offsets that are no move.* Run as the motion in force, `G92 Z-5` after a G0 would be a rapid into the stock that the machine does not make.
- *`//` on Mach3.* Read as a block delete, `//G0 Z-5` would run a move that is commented out.

**Dropped.**

- Incremental centres as a silent default: a wrong pass on a machine that is set to absolute.
- One `mach` dialect for both: G98, G4, the units and the tool change differ.
- Both end points for a Mach3 arc: its facts do not ask for them.

**Cost to change.** `src/mach.rs`, `src/mach_modes.rs`, `Dialect::runs_cycle`, `tests/mach.rs` and `tests/mach_modes.rs`. A fact for the start of a cycle in G91, or for the mode at power-on, changes one check. Subprograms (#9) replace the M98 error.
