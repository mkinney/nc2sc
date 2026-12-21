## #63 - A shapeless tool in a cycle that moves nothing is an error

**Decided.**

1. A tool with no shape (no tools-list entry and no usable comment) that is in a canned cycle or a tapping code is an error that names the tool, even when it makes no move: a `G84` with no axis word, a `G81 R1 F100`, a G33.1 alone. It uses the same rule as for a tool that moves: `tool-unknown`, with the same text ("its 0 moves are not simulated"), once per tool. Main passed the issue's program (`T8 M6`, `G84`, `G80`) with no finding. The interpreter's set of tools in a cycle (filled by the same test that #62 uses for `Refused::in_cycle`) is now `Program::cycled_tools`, and `sim::run` reports each tool in it that has no shape.
2. A cycle block with no axis word is still simulated as no move on every control. The facts do not show that it drills at the current position on any control without a condition, so the stricter behaviour stays: the error of point 1. The facts, per control:
   - **FANUC 0i-F Plus MC** (`fanuc-0if-mc.jsonl`, Operator's Manual B-64694EN-2/01): a block without X, Y, Z, R or another axis word does not drill. G73 p.43, G74 p.45, G76 p.47, G81 p.48, G82 p.50, G83 p.52, G86 p.61, G87 p.63, G89 p.66. There is no such fact for G84, G85 or G88, and none for rigid tapping.
   - **LinuxCNC 2.9.7** (`linuxcnc.jsonl`): a canned-cycle block with all axis words omitted is an alarm. This is stated for G73 and G81 to G89 (p.963), and for G33 (p.947) and G33.1 (p.948). R is not an axis word here.
   - **Tormach PathPilot** (`tormach-pathpilot.jsonl`, Tormach KB Programming - 1100MX p.16): a canned cycle with none of X, Y or Z is an alarm.
   - **Haas NGC mill** (`haas-ngc-mill.jsonl`): Setting 28 decides. When it is on, the cycle runs once at the current XY on a definition block without X and Y. When it is off, the control waits for an X or Y move. The sources are the Operator's Manual 96-8210 Rev V, p.462 and p.510, and the Programming Workbook 2015, p.79. `L0` stops that run whatever Setting 28 says (OM p.462 and p.510). The facts do not give the factory value of Setting 28.
   - **Centroid CNC12 mill** (`centroid-cnc12.jsonl`): the facts do not say. They give only the words that each cycle takes (Mill Operator's Manual p.258 to p.272). No fact covers a cycle block with no axis word.
3. `tests/main_differential.rs` already runs each case with the `G0` before the cycle and without it (ad5d9b5). Its row with no comment, no move and `G84` alone is the case of this issue: a tool with zero moves and no readable comment. Main's data has `P` there, and the check let it pass, because comments on the allow list (also no comment at all) had to give main's outcome. That cell must now be `tool-unknown`, and a pass of main that becomes `tool-unknown` in a `G84` that moves nothing is the one change from main that is allowed. `tests/cycle_no_move.rs` pins the issue's program on all five controls, unreadable comments (`(T8 something)`, `(T8 M6x1)`, a `;` comment), the report once per tool, and the cases that still pass.

**Why.** Never pass silently. A run that never shows a tool proves nothing about it. On Haas with Setting 28 on, the tool cuts at the current position, and on LinuxCNC and PathPilot the block is an alarm. Neither is a no-op that the report may hide. One rule and one text for a shapeless tool, whether or not it moved, keep the report as it was for #54 and #62.

**Dropped.**
- Simulating a bare cycle block as a hole at the current position. Only Haas does it, and only with Setting 28 on, which the program does not show. Simulating it on every control would cut holes that FANUC does not drill. A `--haas-setting-28` option would be a new user-visible switch for a case that point 1 already makes an error when the tool has no shape.
- A different rule name or text for the case with zero moves. The issue asked for consistency with the existing error, and a reader of the JSON report already knows `tool-unknown`.

**Left open (a follow-up issue).** These cases concern a tool that has a shape, which is outside this issue, and none of them is new:
- On Haas with Setting 28 on, a cycle definition block without X and Y, and also without Z (when the depth is still modal), runs at the current XY, but it is simulated as no move.
- On FANUC, a block with only R (no X, Y or Z) also drills: R counts as an axis word in the facts above. gcode-sim's axis test (`words::has_axis`) does not count R, so that block is simulated as no move.
- On LinuxCNC and PathPilot, a cycle block with no X, Y or Z is an alarm on the control, but it passes in gcode-sim. This is the safe direction: the real control refuses the program.

**Cost to change.** Small. The report is one loop in `sim::run` over `Program::cycled_tools`. Simulating a bare cycle block per control would need one dialect rule (with its pages) in `interp.rs`/`cycles.rs`, and Haas would also need a way to give Setting 28.
