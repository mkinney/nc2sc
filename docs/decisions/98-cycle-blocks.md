## #98, #99, #104 - Canned cycle blocks that a control may not run as written

**Decided.** The rules are for LinuxCNC, PathPilot, FANUC, Centroid and Haas; Mach3, Mach4, Mazak, grblHAL and Grbl have their own cycle checks, and points 5 and 6 hold for them too where named. The pages are those of `data/ncfacts`.

1. **A cycle block with no X, Y or Z** (`G81 R1. F100.`, or `R2.` under a kept cycle), rule `cycle-no-axis`:
   - **FANUC**: with an R the hole at the present XY is cut, for G73, G74, G76, G81, G82, G83, G86, G87 and G89 (B-64694EN-2/01 p.43 to p.66: a block does not drill only when it has none of X, Y, Z, R or another axis). A cycle code with no axis word and no R drills nothing, with no finding, by the same facts. For G84, G85, G88 and the rigid tapping codes no fact says it: an error.
   - **LinuxCNC** (p.963) and **PathPilot** (KB 1100MX p.16): an error, because the control gives one.
   - **Haas**: Setting 28 decides (96-8210 p.462 and p.510), and the program does not show it: an error. With L0 the block only stores its data: no finding. A cycle code with Z and no X or Y also depends on Setting 28; it is drilled, as with the preferred ON, with a warning.
   - **Centroid**: no fact: an error.
   - A new R is kept for the next hole on every control, also after the error (LinuxCNC p.962, PathPilot KB 1100MX p.15).
   - A dwell in the block changes nothing: `G4 P1 G81` is an error as `G81` is, and the X that is the time of a dwell (FANUC, Centroid) is no hole position. On FANUC this is an error also with no R, because no fact says whose the P or the X is.
2. **A machine move with a cycle in force**, rule `machine-move`: G28 or G30 on FANUC is an error (alarm PS0044, B-64697EN/01 p.412). For G28, parameter 5162 bit 0 can switch that alarm off (p.296); the program does not show it, so it stays an error. No fact says that the parameter holds for G30. G53 on LinuxCNC (p.954) and PathPilot (KB 1100MX p.13) is an error, also after G2 or G3, because they need G0 or G1. For every other pair of these controls and codes no fact says what happens: a warning, once. After G80, G0 or G1, also in the same block, there is no finding.
3. **A cycle or arc code in the block of G28, G30 or G53** is an error (`motion-codes`), and nothing of the motion is run. Main ran only the machine move. Two different codes of G28, G30 and G53 in one block are the same error, on Mach3 and Mach4 too: the last one hid the other. PathPilot allows one code of a group in a block (KB 15L p.4; all three are in group 0, KB 1100MX p.4); for the others no fact says which one takes the axis words. The same code twice asks for one move, with no finding.
4. **An R in a block that does not run the cycle in force** (a dwell, G28, G30, G53) is an error, and the R is not used.
5. **A word given twice** is an error on all controls that use the shared reader (`word-twice`), for each letter but G and M: LinuxCNC p.920, PathPilot KB 1100MX p.1, Mach3 p.116, Mach4 p.10. FANUC takes the last one or gives an alarm, by a parameter (B-64697EN/01 p.257), so the first one, which main used, is never right. For the others no fact says which one counts. With such a word of the path, the motion of the block is not run. Left to other checks: I, J and K of G65 and G66, which take sets of them, the words of a subprogram call, and S ([106-spindle-stopped.md](106-spindle-stopped.md): the last one counts). The R of an arc with a `,R` beside it is no word given twice (B-64694EN-2/01 p.92): it is an error too, because the corner is not simulated, and the text says so.
6. **One P for G54.1 and a G4 or G30, or a cycle code that dwells for its P** (G76, G82, G88, G89: B-64694EN-2/01 p.46, p.49, p.64, p.66), is an error, and the report gives the work offset no number. Where the dwell has its time in X (`G54.1 P2 G4 X1.` on FANUC), the P is of G54.1. A P beside G54.1 and another cycle code is read as that of G54.1, as before: some of those cycles can dwell too, but `G54.1 P2 G81 X0. ...` is an ordinary block.
7. **G0 to G3 end a cycle:**
   - **In a block with no axis word** (`G0`, then `G81 R2.`) they drop its Z, its R and its start level, on every control of the shared reader, as G80 and `G0 X0.` did before (LinuxCNC p.965; Haas 96-8210 p.409 names G0 and G1). So a later cycle needs its own Z and R. Before, a FANUC block with R alone drilled to the depth of the cancelled cycle.
   - **Beside a cycle code on FANUC**, in either order, they cancel it: G73 p.43, G74 p.45, G76 p.47, G84 p.58, G85 p.60, G86 p.61, G87 p.63, G88 p.65, G89 p.67 (B-64694EN-2/01). For G81, G82 and G83 no fact says it. The block is an error (`modal-group`), no motion of it is run, and G0 to G3 stay in force. The same pair on the other controls, and the other pairs of one group, belong to #100.

**Why.** Each of these passed with a hole, a word or an alarm of the control missing from the report.

**Dropped.**
- Drilling on R alone on every control: only the FANUC facts say that it drills.
- An error on Haas for `G81 Z-5. R1.` after a move to the hole. That is an ordinary Haas program and right with the preferred setting, so it would be a false error.
- An error for the pairs of point 2 that no fact calls an alarm.
- An error for G53 right after G80 on LinuxCNC and PathPilot. Read strictly, the fact covers that too (no G0 or G1 is in force), but #99 asks for no finding there.
- Running `G0 G86 X5. Z-4.` on FANUC as the rapid that it is by the facts: nobody writes that on purpose, and an error says so.

**Cost to change.** Small: the rules are in `src/cycle_block.rs` and `src/block_words.rs`. A new fact for a control changes one arm. A `--haas-setting-28` option would replace the error and the warning of point 1.

**Left open.** Counts that are not whole (#104 case 3) are in the PR of the group of #101.
