## #148 - Two M codes in a block, and M19 beside a spindle start, are not silent

It goes on from [100-block-codes.md](100-block-codes.md), which left these points open.

**Decided.**

1. **Two M codes in one block on Haas, Centroid and Mach4** are one error, `one-m-code`, that names them (`M3 M8`, `T1 M6 M3`, `M6 M6`, `M0 M30`). Two codes of the spindle group keep the error `modal-group`, and a call beside another M code keeps `subprogram`: one finding for one block.
2. The codes of such a block are still run, so that one slip gives one error and not a row of them (a cut with the spindle off, for example). The exception is an M2 or M30 beside an M0 or M1: it does not end the run, as on LinuxCNC (#100), so what comes after it is checked too.
3. **M19 beside M3 or M4** is the error of point 1 on Haas, Centroid and Mach4. On FANUC, Mach3 and Mazak it is the warning `spindle-unsure`: no fact says which of the two runs last. This is the line of [106-spindle-stopped.md](106-spindle-stopped.md): an error where a fact says that the spindle stands still, else a warning. LinuxCNC and PathPilot keep their error (#100). `M5 M19` has no message on FANUC, Mach3 and Mazak: the spindle stands still in either order.
4. **`:1234` on FANUC** stays a warning before the first unit or move, the line is skipped, and an M98 to that number is an error. The warning now says to write the number with an O.

**Why.** The facts (`data/ncfacts/`; the page is the PDF page):

| Rule | Fact |
|---|---|
| One M code in a block | `haas-ngc-mill` M-code p.467 and program-format p.236 (96-8210 Rev V), Workbook p.16 and p.122; `centroid-cnc12` M-function p.278; `mach4` block p.10 |
| M19 turns the spindle to an angle | `mazak-eia-iso-640m` M19 p.33; no line on M19 with M3 for FANUC, Mach3 or Mazak |

An error and not a warning for point 1, because three manuals say plainly that it is not allowed, and because a control that drops the M3 of `M3 M8` cuts with the spindle off. None of the programs stored in this repository has such a block.

For point 4 no page of a FANUC manual could be opened for this change, and `data/ncfacts` has none on the form. A wrong guess would join a call to a program that the control may not find. As it is, nothing passes in silence.

**Dropped.**
- *A warning for point 1.* A warning does not fail the verdict, and the block is outside the manual of the control.
- *Not running the codes.* The report would then blame each later cut.
- *An error for M19 beside M3 on FANUC, Mach3 and Mazak.* No fact refuses the block.
- *Reading `:1234` as `O1234`.* It needs a page of a control manual; the fact is added in CamCraftLabs first.

**Cost to change.** Point 1 is one list of controls in `src/block_m_codes.rs`. A fact for the order of M19 and M3 changes one condition there. A fact for `:` would be one line in `line_comments` (`src/modal_groups.rs`), which the reader of the calls uses too. Tests: `tests/block_m_codes.rs`.
