## #100, #102, #103 - A block whose codes cannot be run as written is an error, not a guess

**Decided.** `src/block_codes.rs` checks the codes of a block before any of it runs, on every control of the shared reader (LinuxCNC, PathPilot, FANUC, Centroid, Haas, Mach3, Mach4, and Mazak where its own check does not do it). Grbl, grblHAL, Okuma and SINUMERIK had such checks already.

- **Two codes of one modal group** (#100) are one error, `modal-group`, that names them, and none of them is run. After two motion codes, the motion in force and the axes that the block names are not known. After two of G90 and G91, of G20 and G21, or of G28, G30 and G53, the axes are not known. G40, G41 and G42 keep their own error (`cutter-comp`, #1).
- **On the controls that run the last code of a group** (FANUC, Centroid, Mach4) two different codes are the same error. The same code twice (`G1 G1`) is an error only on LinuxCNC, PathPilot and Haas, which refuse the block; elsewhere it has one meaning.
- **G80** is in the group of G0 to G3 on LinuxCNC and PathPilot, so `G80 G0` is an error there and a good block on the other controls.
- **G0 to G3 beside a cycle code** is an error on the controls where they are two groups.
- **M words:** M3, M4 and M5 on every control; on LinuxCNC and PathPilot also the stop, coolant and override groups.
- **Mazak:** G90 and G91 may share a block, so that pair is left to `mazak.rs`.
- **A block with only text** (#102, `123`) is the error `word-format`. Text after a `%` is an error on LinuxCNC and Haas, whose facts give the mark a line of its own, and a warning on the others, where no fact allows or forbids it. A `%` with only a comment, or a line of characters that do not print, is a warning. On Centroid a line that starts with `:` is a comment, with a warning, because the control wants it in the first column.
- **A code with more than one decimal** (#103: `G1.04`, `M30.01`), or with a sign, is the error `code-not-interpreted` and is not rounded. Zeros are allowed (`G01.00`).
- **Only the cycles that the facts give to a mill are run** (#103, `Dialect::runs_cycle`). So G81.1 is an error, and G84.2 and G84.3 run on FANUC and Mach4 only. Also no longer run: G76, G87 and G88 on LinuxCNC, G74, G76 and G87 on PathPilot, and G86, G87 and G88 on Centroid.
- **A hole with a Z or R kept from the other of G90 and G91** (#103) is the error `cycle`: no fact says how the control reads it.

**Why.** Each of these passed in silence, and the cut that was shown depended on the word order, on rounding or on a guess. The facts, in our own words (`data/ncfacts/`; the page is the PDF page):

| Rule | Fact |
|---|---|
| At most one G word and one M word of a group in a block | `linuxcnc` G and M p.920; `tormach-pathpilot` block-format, KB 1100MX p.1; `haas-ngc-mill` program-format p.236 (G) |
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

#100 says that Centroid refuses a block with two codes of a group. The fact at p.240 says that the last one is run; the error here holds either way.

**Dropped.**
- *Running the last code on FANUC, Centroid and Mach4.* It is what they do, but such a block is most often a slip, #100 asks for an error, and G40 to G42 have one already (#1). On FANUC it would also be wrong for G90 with G91, and for a motion code before a cycle.
- *An error for `%1234` on every control.* No fact refuses it on PathPilot, FANUC, Centroid or Mach4, and the text moves nothing.
- *Taking a kept Z or R as the level that it was in the first mode.* That may be what a control does, but no fact says so.

**What it does not check.** Haas (p.236), Centroid (p.278) and Mach4 (p.10) take one M code in a block. A block with two M codes of different groups (`M3 M8`) is still run there with no message. PathPilot's facts disagree about G88 on a mill (Post Processor Guidelines p.1 and p.5), so it is still run.

**Cost to change.** The groups are tables in `src/block_codes.rs`, and the cycles one list for each control in `src/dialect.rs`. Tests: `tests/block_codes.rs` and `tests/cycle_codes.rs`. A fact for a Z or R kept across G90 and G91 would replace one check in `src/cycles.rs`.
