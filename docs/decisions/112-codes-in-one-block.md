## #112 - Codes that share a block, Okuma forms, Haas G174 and G184, and the words around a transform

Also #114, #61 and #117. This file corrects some sentences of [8-okuma-osp.md](8-okuma-osp.md) and [11-transforms.md](11-transforms.md), which stay as they were written.

**Decided.** What is accepted now, and was an error:

- **G54.1 P in the block of an arc** (FANUC, Haas, Centroid, Mazak; on Centroid also `G54 P`, on Haas also `G154 P`, 96-8210 p.441). The P is the number of the offset, not a count of turns. No Haas fact names G54.1: gcode-sim read it there before #112 and still does. G154 itself is still `code-not-interpreted`. The P must be a number of an offset: a whole number from 1 to 12 on Centroid (CNC12 mill manual p.253), 99 on Haas (p.441), and 300 on FANUC (D74F-0210-PB11/02.1 p.106; a control with the smaller option has 48) and Mazak (H740PB0041E p.316, where P0 is P1). Any other P is an error (`work-offset`), beside an arc or not. A `G54 P` on FANUC (no fact says what it does), a second P, and a P with no such code stay `arc-turns`. On Mach3 and Mach4 the P of G59 (Mach3 p.128, Mach4 p.45) and of Mach4 G54.1 (p.45) is the number too, with the limits of [4-mach-dialects.md](4-mach-dialects.md).
- **Centroid: the P of G64** (preset 0 to 99, CNC12 mill manual p.254) is not a wrong number of a G54 beside it. A P from 1 to 12 there can be of either code, and no fact says which: a warning, and an error with a travel to check. The same holds for G54 beside a cycle code, or while a cycle that may take a P is in force. G73 (p.258), G81 (p.263) and G83 (p.267) have no P, so while one of them is in force the P is of G54, and a wrong number beside one of them or under it is an error.
- **G80 after G0 to G3 in one block** (FANUC, Haas, Centroid, Mazak). G80 is of the group of the cycles and G0 to G3 of another one, so the motion stays in either order. On LinuxCNC, PathPilot, Mach3 and Mach4 it is still an error, which now names the two codes.
- **G80 alone on Centroid** goes back to the G0 to G3 that was in force before the cycle (CNC12 mill manual p.260), so `G80`, `X20` is a move. After a cycle no fact says so for the others: there it stays `no-motion-mode`.
- **G80 with no cycle in force** (FANUC, Haas, Centroid, Mazak, Mach4) cancels nothing, so the G0 to G3 before it stays: `G1 X9.`, `G17 G40 G80 G90`, `X12.` is a feed move. G0 to G3 hold until another code of their group (Haas 96-8210 p.357, FANUC D74F-0210-PB11/02.1 p.104, Mach4 p.11), and G80 is of group 09 (Haas p.353, FANUC p.127, Mazak H740PB0041E p.33, Mach4 p.12). No Mazak record says in words that G1 is modal; it is read so there everywhere else. On LinuxCNC, PathPilot and Mach3, G80 is of the group of G0 to G3 and ends the motion.
- **Okuma: a full circle whose block names the third axis where it already is.** The manual limits a helix to less than 360 degrees (5228-E-R9 p.40, PDF p.52), and this is no helix. No fact says that the control refuses the word. The position is the same only when the number was written with the work offset and the tool length offset that are in force now. With another one the axis may move, which makes a helix of a full turn, so it is an error. An incremental zero is no move in another work offset; after a new length offset it is an error too, because no fact says if the block takes the new length up. For the same reason a Z in G91 does not settle where a later Z in G90 is: only a Z in G90 does. After a first Z in G91 a later incremental zero is no move, whether the first one took the length up or not.
- **Okuma: a helix whose end is only just off the line of a full turn.** The allowance is float rounding (1e-10 mm, more for coordinates over 56 m or a radius over 50 mm), not 1e-6 mm. In steps of 0.001 mm, an end that is off the line is so by at least 0.000001 / radius mm, so up to a radius of 700 mm no such helix is refused.
- **Okuma: `N1 /G0`, `/1`, `/2`, `/3`.** Read as `/G0`, with its `block-skip` warning. Any other number after the slash is an error.
- **`G80 G50` in one block** after a cycle under a scaling: the G80 ends the cycle, as for the mirror cancels.

What is an error now, and passed:

- **A motion code that cannot be beside G80, in either order.** `G0 G80` was an error and `G80 G0` passed; the order of the words does not decide it. The block is not run, with or without axis words.
  - LinuxCNC (p.920) and PathPilot (KB 1100MX p.4) take one code of a modal group in a block, and G80 is of the group of all motion codes.
  - Haas has the same rule (96-8210 p.461), and there G80 is of the group of the cycles. `G80 G81` is an error, `G80 G0` is not. For Mazak no fact says which of the two counts, so it is an error too.
  - FANUC (D74F-0210-PB11/02.1 p.115) and Centroid (CNC12 mill manual p.240) run the last code of a group, so `G80 G81` stays a cycle there.
  - Two motion codes beside G80 are an error on FANUC, Haas, Centroid and Mazak.
  - Mach3 and Mach4: `G80 G0` still runs, now with the warning `g80-not-alone`. The Mach4 guide wants G80 on its own line (p.58), but no fact says that the block is refused.
- **Okuma: a dwell over 99999.999 s.** Two manuals give two limits: 99999.999 s for the P200M (5228-E-R9 p.41, PDF p.53) and 999999.99 s for the P300S and P300L (alarm list p.313). The lower one is the safe one: a dwell that long is no normal program.
- **A start code and its cancel in one block** (`G68 ... G69`). FANUC runs the last code of a group (D74F-0210-PB11/02.1 p.115), so there a cancel before the start is read; not for the mirror, whose two codes both take X and Y.
- **G68 or G51 with no centre right after a cancel.** The facts say "current position" (Haas 96-8210 p.398) and "last commanded position" (p.388), not which value that is then.
- **A Z in a block with G43 or G44 and G51.** It may be the move or the centre.
- **A hole that leaves out an X or Y (a radius or an angle under G16) that only a K0 or L0 block before it gave** (FANUC, Mach3, Mach4). The fact says that K0 stores the cycle and drills nothing (D74F-0210-PB11/02.1 p.180), not whether the control keeps the position. It is no error when the word changes nothing: the same number in the same work offset. In another work offset the same number is another place, so the axis is open. In G91 a next hole that names the axis is an error too, because it is measured from that position, and a zero in a second K0 block settles nothing.
- **A repeat count that the control does not take.** LinuxCNC (p.963) and PathPilot (KB 1100MX p.16) refuse 0. On Centroid the word is K (CNC12 mill manual p.259), not L as before: K0 and an L other than 1 are errors, because no fact explains them, but the L of G83 is a dwell (p.267). On FANUC the word is K, and L is of the Series 15 format only (B-64694EN-2/01 p.207): an L other than 1 is an error, because the program does not say which format the control is set to. G84.2 and G84.3 are of that format (p.77), so there the word is L. On every control a count that is not a whole number from zero up is an error; before, it was rounded. The text of the word is read, not only its value: `L1.00000000000000001` is not whole, though it is 1 as a floating-point number. The same holds for the P of a work offset.
- **A cycle that takes the Z, R, X or Y of a cycle that a G0 to G3 ended.** Haas (96-8210 p.409) and LinuxCNC (p.965) end the cycle at that code. A move did so before on every control; now the code alone (`G0`) does too. So `G0`, `G81 X5.` is "without Z or R", and an X that a K0 block left open is not open for the next cycle. `G0 G81 X5.` in one block is the same error, and not a hole with the Z and R of the old cycle. (With its own Z and R the hole is drilled as before; G0 to G3 beside a cycle code is a question of #100.)

What moves now, and did not:

- **Haas: X and Y in a block with L0.** The control goes there without the Z operation, and the cycle stays in force (96-8210 Rev V p.465). It is run as a rapid at the Z where the tool is, so it is checked as a rapid, and the next hole, G91 word or move starts from there.
- **A block with a count of 0 does not check the levels** (R above the bottom, a known start in G91): it drills nothing, and the next hole can give others. That hole is checked.

What the simulation does with a code that it refuses:

- **Haas G174 and G184.** X, Y and Z are the bottom of their own hole (96-8210 p.447), so they are no move of the G0 before them, and X, Y and Z are not known afterwards. The codes are of group 00, for their own block, and the other groups stay (Haas Mill Programming Workbook 2015 p.20), so the next block runs in the motion before them, from the unknown place. The run still fails with `code-not-interpreted`.
- **The `arc-radius` text** says "over LinuxCNC's limits (this control's own are not known)" for Mazak, Grbl, grblHAL, Mach3 and Mach4, as for SINUMERIK. The limits did not change.

**Correction of #11.** "An arc as first move is an error" holds for a rotation, a mirror and a scaling. After G16 it is allowed: polar coordinates leave no axis open, and a first block with only a radius or only an angle is an error.

**Why.** A false error teaches the user to ignore the errors, and a silent choice between two readings can pass a bad program. The pages are those of the page-checked records in `data/ncfacts`, and for Okuma also those that #114 gives.

**Not covered.** On FANUC, after `X20. K0`, `G80`, a move that leaves out X is run from where the tool was, with no message: K0 is taken to store data and move nothing.

**Left to the owner.** #117 item 1: whether an axis that a scaling moved stays open until a G90 move names it. Now a first move without it is a warning, and the axis then counts as known.

**Dropped.** An error for each G80 on Mach4 that is not on its own line (p.58): `G17 G40 G80` is a normal first block. A general check of two codes of one group: that is #100. An error on every K0 block with X or Y: `G81 X10. Y0. ... K0` before a list of holes is a normal form.

**Cost to change.** Each rule is one function in `src/block_codes.rs`, `src/cycle_hold.rs`, `src/offset_p.rs` or `src/okuma_skip.rs`, with its tests in `tests/block_codes.rs`, `tests/shared_words.rs`, `tests/transforms/one_block.rs` and `tests/okuma_forms.rs`.
