## #100, #102, #103 - A block whose codes cannot be run as written is an error, not a guess

**Decided.** `src/modal_groups.rs` checks the codes of a block before any of it runs, on every control of the shared reader (LinuxCNC, PathPilot, FANUC, Centroid, Haas, Mach3, Mach4, and Mazak where its own check does not do it). Grbl, grblHAL, Okuma and SINUMERIK had such checks already.

- **Two codes of one modal group** (#100) are one error, `modal-group`, that names them, and none of them is run. After two motion codes, the motion in force and the axes that the block names are not known. After two of G90 and G91, of G20 and G21, or of the one-shot codes (G4, G9, G10, G28, G30, G52, G53, G92; on FANUC, Haas and Mach4 all of their group 00, so G05.1 and G08 on FANUC too), the axes are not known. G40, G41 and G42 keep their own error (`cutter-comp`, #1).
- **On the controls that run the last code of a group** (FANUC, Centroid, Mach4) two different codes are the same error. The same code twice (`G1 G1`) is an error only on LinuxCNC, PathPilot, Mach3 and Haas, which refuse the block; elsewhere it has one meaning.
- **G80 beside a motion code** is decided in [112-codes-in-one-block.md](112-codes-in-one-block.md), with its own rules (`no-motion-mode`, and the warning `g80-not-alone` on Mach3 and Mach4). Only what that check does not report is `modal-group` here: a G80 after a cycle code (`G81 G80`) on FANUC, Centroid, Mach3 and Mach4, two motion codes beside a G80 on Mach3 and Mach4, and G80 twice where the control refuses it.
- **G0 to G3 beside a cycle code** is an error on the controls where they are two groups, and the data of an older cycle is dropped, so it drills no later hole. On FANUC the check and its text are those of [98-cycle-blocks.md](98-cycle-blocks.md) point 7.
- **Two different codes of G28, G30 and G53** keep the error `motion-codes` ([98-cycle-blocks.md](98-cycle-blocks.md) point 3), and **a start code of a transform beside its cancel** keeps that of [112-codes-in-one-block.md](112-codes-in-one-block.md).
- **M words** (`src/block_m_codes.rs`): M3, M4 and M5 on every control; on LinuxCNC, PathPilot and Mach3 also the stop, tool change (M6 twice), coolant and override groups; on LinuxCNC M62 to M68, M100 to M199, and M19 with M3, M4 or M5; on PathPilot M64 with M65. PathPilot's table does not have the tool change or M19: M6 twice, and M19 beside M3 or M4, are errors there because the result is not known, and `M5 M19` is good. An M2 or M30 beside a stop (`M0 M30`) does not end the run, so what comes after it is checked too; `M2 M30` ends it, because both do.
- **G33.1 beside another motion code** keeps its own error, `rigid-tap`, and no motion is in force after it, in any word order.
- **Mazak:** G90 and G91 may share a block, so that pair is left to `mazak.rs`.
- **A block with only text** (#102, `123`) is the error `word-format`. Text after a `%` is an error on LinuxCNC and Haas, whose facts give the mark a line of its own, and a warning on the others, where no fact allows or forbids it. A `%` with only a comment, or a line of characters that do not print, is a warning. On Centroid a line with `:` in its first column is a comment, whatever comes after it; a `:` anywhere else is an error. **On FANUC** a `:` with only digits (`:1234`), before any unit or move, is a warning and not an error: [a third-party page](https://industrialmonitordirect.com/blogs/knowledgebase/fanuc-0-rs-232-o-replaced-with-colon-fix-in-cimco-edit) says that older controls write the program number so. No FANUC manual page that could be opened says it, so the number is not read as an `O` number, and an M98 to it is an error.
- **A code with more than one decimal** (#103: `G1.04`, `M30.01`), or with a sign, is the error `code-not-interpreted` and is not rounded. So `M98.01` calls nothing and `M99.01` is no return. Zeros are allowed (`G01.00`).
- **Only the cycles that the facts give to a mill are run** (#103, `Dialect::runs_cycle`). So G81.1 is an error, and G84.2 and G84.3 run on FANUC and Mach4 only. Also no longer run: G76, G87 and G88 on LinuxCNC, G74, G76 and G87 on PathPilot, and G86, G87 and G88 on Centroid.
- **A hole with a Z or R kept from the other of G90 and G91** (#103) is the error `cycle`: no fact says how the control reads it. **Haas is the exception:** a G91 block with no Z, no R and no cycle code, after a G90 cycle, drills at the levels of that cycle. There too, Z or R alone, a cycle code given after the first hole (in the block, or in one before it with no hole, such as `G91 G83 Q1.` and then `X5.`), and a G90 block after a G91 cycle stay errors. An R in a Haas block that drills no hole (`G91 R-8.`) is the R of the next holes, in the mode of its block, and ends the row, so a G91 hole after it is this error too. The R of G68 and of M19 is an angle and changes nothing.

**Why.** Each of these passed in silence, and the cut that was shown depended on the word order, on rounding or on a guess. The facts, in our own words (`data/ncfacts/`; the page is the PDF page):

| Rule | Fact |
|---|---|
| At most one G word and one M word of a group in a block | `linuxcnc` G and M p.920; `tormach-pathpilot` block-format, KB 1100MX p.1; `haas-ngc-mill` program-format p.236 (G) |
| The same, with G80 and the cycles in the motion group, and the stop, coolant and override groups | Mach3: [Using Mach3Mill](https://www.machsupport.com/wp-content/uploads/2013/02/Mach3Mill_1.84.pdf), Release 1.84, printed p.10-12 (PDF p.116) and Figure 10.3, p.10-14 (PDF p.118) |
| G4, G9, G10, G28, G30, G52, G53 and G92 are one group | `fanuc-0if-mc` 00 p.27-29, and FANUC America training p.124-127 (more codes); `centroid-cnc12` B p.239-240; `mach4` 00 p.11-13 (more codes); `haas-ngc-mill` 00 p.351-354 (more codes) |
| M62 to M68 are one group | `linuxcnc` M5 (I/O pins) p.924 |
| M6 is a group | `linuxcnc` M6 (toolchange) p.924; `mach3` M06 p.105 (Turn guide) |
| M19 is in the group of M3, M4 and M5 | [LinuxCNC M-code page](https://linuxcnc.org/docs/html/gcode/m-code.html), M19 |
| M100 to M199 are one group | `linuxcnc` M10 (user defined) p.924 |
| One relay (M64 or M65) in a block | `tormach-pathpilot` M64 and M65, UM10564 (24R router) p.190 |
| A G91 block with only X and L goes on with the holes of the G90 cycle before it | Haas: [Mill Programming Workbook](https://www.haascnc.com/content/dam/haascnc/en/service/reference/programming-workbooks/mill---programming-workbook.pdf), PDF p.78 |
| The last code of a group is run | `fanuc-0if-mc` block p.115 (FANUC America training); `centroid-cnc12` block p.240; `mach4` block p.10 |
| G90 and G91 in one block each hold for the words after them | `fanuc-0if-mc` G90 p.115 (FANUC America training); `mazak-eia-iso` G90 p.38 |
| G80 and the cycles are in the motion group | LinuxCNC G-code overview, Table 5 (linuxcnc.org/docs/html/gcode/overview.html); `tormach-pathpilot` G80, KB 1100MX p.4 |
| G0 to G3 in the block of a cycle cancels it | `fanuc-0if-mc` G74 p.45, G76 p.47, G84 p.58, G85 p.60 |
| `%` has a line of its own | `linuxcnc` file-structure p.908; `haas-ngc-mill` program-format, Workbook p.28 |
| `:` in the first column starts a comment | `centroid-cnc12` : p.194 |
| G76 is a lathe thread; G87 and G88 are not implemented | `linuxcnc` G76 p.960, G87 and G88 p.930 |
| No G74 or G87 on a mill, G76 on a lathe only | `tormach-pathpilot`, PathPilot Post Processor Guidelines p.1 and p.5 |
| The cycles of Centroid | `centroid-cnc12` in_modal_group G p.239-240 |
| G84.2 and G84.3 are rigid tapping in the Series 15 format | `fanuc-0if-mc` G84.2 p.40, p.77; `mach4` p.67 |

#100 says that Centroid refuses a block with two codes of a group. The fact at p.240 says that the last one is run; the error here holds either way. Mach4 (p.10) leaves group 00 out of its rule that the last code is run, and does not say what two codes of it do, so the message there says that it is not known.

The Haas page does not say in words that the levels stay. Its example gives Z and R in the G90 block, then a block with G91, an X step and a repeat count, and says that this drills that many more holes, equally spaced. Read as distances from the start height, the same numbers would not give that row. The facts of Mach3 for these groups in `data/ncfacts` are of the Turn guide; the Mill guide, named above, has the same rule and table. Neither page is a line in `data/ncfacts` yet: facts are added in CamCraftLabs first.

**Dropped.**
- *Running the last code on FANUC, Centroid and Mach4.* It is what they do, but such a block is most often a slip, #100 asks for an error, and G40 to G42 have one already (#1). On FANUC it would also be wrong for G90 with G91, and for a motion code before a cycle.
- *An error for `%1234` on every control.* No fact refuses it on PathPilot, FANUC, Centroid or Mach4, and the text moves nothing.
- *Reading `:1234` on FANUC as `O1234`.* It needs a page of a control manual.
- *Taking a kept Z or R as the level that it was in the first mode, on every control.* Only the Haas page supports it.

**What it does not check.** Haas (p.236), Centroid (p.278) and Mach4 (p.10) take one M code in a block. A block with two M codes of different groups (`M3 M8`) is an error there since #148 ([148-two-m-codes.md](148-two-m-codes.md)). PathPilot's facts disagree about G88 on a mill (Post Processor Guidelines p.1 and p.5), so it is still run.

**Cost to change.** The groups are tables in `src/modal_groups.rs` and `src/block_m_codes.rs`, and the cycles one list for each control in `src/dialect.rs`. Tests: `tests/modal_groups.rs`, `tests/block_codes_controls.rs`, `tests/block_codes_groups.rs`, `tests/block_codes_last.rs` and `tests/cycle_codes.rs`. A fact for a Z or R kept across G90 and G91 would replace one check in `src/cycles.rs`.
