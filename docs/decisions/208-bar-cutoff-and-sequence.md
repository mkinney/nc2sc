## #208 - A bar that is sawn off, several programs on one bar, and a flat tip

The three points of the issue that [208-bar-report.md](208-bar-report.md) left open.

**Decided.**

| Point | Choice |
|---|---|
| Where the part is cut off | `--cut-off X`, at most two of them. Only the comparison with the model stops there. The side of the part is worked out from the model |
| The model is on both sides of the X | The error `cut-off-in-part`, and that X is not used: else a wrong number would hide a part of the model |
| Two X on one side of the model | The nearer one counts, and the other is the warning `cut-off-one-side`: it can be the sign of a wrong `--model-offset` |
| `--cut-off` with no `--model` | Refused, because it would do nothing |
| Several programs on one bar | `--before <program.nc>`, in order, at most 15, only with `--bar`. Each one cuts what the ones before it left. An error in any of them fails the run, and its text ends with the name of the program |
| Two programs with one file name | Refused: a finding could not say which of them it means |
| Work offsets | More than one over all the programs is the error `a-work-offsets`, as in one program. A program that cuts and names none counts as one more, also beside `G54`: it cuts in the offset that the control has at the start, and nothing in the program says which. When no program names one, all are in that one, and it is no error |
| One T number, two tools | When the comments of two programs say two tools for one T that a program uses, the error `tool-comments-disagree`, as in one program. The tools list goes before the comments |
| A program cuts with no tool length offset, and another one on the bar takes one | `length-cancelled`, with the severities of one file (below). A bar where no program takes one gets no message |
| A program that cuts before it gives A an angle | The error `a-not-set` when the program before it did not end at A0. Else the warning, as for a single program |
| A flat tip | `tip=<diameter>` for `chamfer` only, from 0 to less than the diameter. The cone starts at the edge of the flat |

**What `--cut-off` does not change.** The chuck, the holder, the rapids and the turns of A are checked on the whole bar, because the bar is whole while the program runs. The written part shows the whole bar too. The note `cut-off` says which X was compared, and the brief output has it with the first findings.

**Why not a longer model or `--other-setup`.** A model with the rest of the bar on it is not the part. `--other-setup` excuses metal that is left, but a slot that runs on past the part is a cut where the model has nothing to compare.

**What the programs share.** The tools list, the control, the fixtures and the travel are the same for all. The bar is taken as not moved in the chuck between them. `run`, `travel` and the cycle time are those of the last program; `bar.before` has the `run`, the errors and the warnings of each earlier one, but not its `travel`: what it does past the travel is in the errors.

**The tool length offset from one program to the next.** Each program starts with what the one before it left:

- A program that cuts with none, before one that takes one: the warning of one file, at the first cut of each such tool.
- After one that takes one, with the same tool or another: a warning that says "not sure", because no fact settles what the end of a program does to the offset:

| Control | What `data/ncfacts` says of M30 and G43 |
|---|---|
| Haas | M30 cancels it (96-8210 p.387, Workbook p.49); since software 100.16.000.1041 it does not (96-8210 p.476). The program does not say which software it is |
| FANUC | M30 is a reset (America training p.121), and P5003#6 decides if a reset cancels it (B-64697EN/01 p.289) |
| Centroid | M30 does nothing, but the macro `mfunc30.mac` can change that (CNC12 p.282) |
| LinuxCNC (2.9.7 p.978), PathPilot (KB p.19), grblHAL (p.16), Mach3 (p.137), Mach4 (p.84) | What M30 sets back is named, and the length offset is not. No record says that it stays |

- LinuxCNC, a program that ends with `%` and no M2 or M30: the modes stay on (p.927), so it is as in one file: no message for the same tool, and for another one an error when Z is given again in G90.
- After a G49, in either program, the offset is off on every control: an error for the same tool when Z is given again in G90, a warning for another one, as in one file.
- A turn of A in a program with no offset, beside one that takes one, is `a-turn-not-judged` where it is in one file.

**Dropped:** an error on LinuxCNC for another tool after M30. If the offset stays, the tool has that of the other one; if it does not, a tool with no length is right, and no record says which it is.

**Tools that were set by hand.** On a bar where no program takes a length offset, whether a program has one tool is asked of each program alone. So two programs with one tool each are read as two tools that were each set by hand, and Z must be set again between them.

**The JSON report** gets `bar.before`, `bar.cut_off_x_mm`, `bar.compared_x_mm` and `bar.least_turn_room_program`, and `program` beside a `line` of the comparison when that line is of an earlier program. With no new option, no old key changes its meaning.

**A chamfer with a flat tip in `--rebuild`** is listed as not rebuilt when it goes straight down: its hole has a flat floor, and a drill feature would have a point.

**Dropped.** A list of programs in a file, and an own tools list for each program: the T numbers of one machine mean one tool.

**Cost to change.** `src/rotary/before.rs`, `src/length_carry.rs`, `run_indexed_after` in `src/rotary/run.rs`, `kept` in `src/rotary/compare.rs`, and `Shape::Chamfer` in `src/tools.rs`. The tests are in `tests/indexed_before.rs`, `tests/indexed_lengths.rs`, `tests/indexed_cut_off.rs`, `tests/indexed_command.rs` and `src/tools_tests.rs`.
