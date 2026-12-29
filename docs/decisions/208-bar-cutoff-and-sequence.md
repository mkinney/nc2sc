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
| A program that cuts before it gives A an angle | The error `a-not-set` when the program before it did not end at A0. Else the warning, as for a single program |
| A flat tip | `tip=<diameter>` for `chamfer` only, from 0 to less than the diameter. The cone starts at the edge of the flat |

**What `--cut-off` does not change.** The chuck, the holder, the rapids and the turns of A are checked on the whole bar, because the bar is whole while the program runs. The written part shows the whole bar too. The note `cut-off` says which X was compared, and the brief output has it with the first findings.

**Why not a longer model or `--other-setup`.** A model with the rest of the bar on it is not the part. `--other-setup` excuses metal that is left, but a slot that runs on past the part is a cut where the model has nothing to compare.

**What the programs share.** The tools list, the control, the fixtures and the travel are the same for all. The bar is taken as not moved in the chuck between them. `run`, `travel` and the cycle time are those of the last program; `bar.before` has the `run`, the errors and the warnings of each earlier one, but not its `travel`: what it does past the travel is in the errors.

**Tools that were set by hand.** Whether a program has one tool and no G43 is asked of each program alone. So two programs with one tool each are read as two tools that were each set by hand, and Z must be set again between them.

**No length offset beside a program that takes one.** When one program cuts and never takes a tool length offset, and another one on the bar takes one, its tools were hardly set by hand. The first cut of each of its tools is then the warning `length-cancelled`, in both orders, as for a tool that cuts before the first G43 of a single program. It is a warning and not an error, because the tool may really have no length. The room at the turns of A of that program is still judged at the height that the program writes; the warning says that this height may be wrong too. A tool that was given H0 is not told.

**The JSON report** gets `bar.before`, `bar.cut_off_x_mm`, `bar.compared_x_mm` and `bar.least_turn_room_program`, and `program` beside a `line` of the comparison when that line is of an earlier program. With no new option, no old key changes its meaning.

**A chamfer with a flat tip in `--rebuild`** is listed as not rebuilt when it goes straight down: its hole has a flat floor, and a drill feature would have a point.

**Dropped.** A list of programs in a file, and an own tools list for each program: the T numbers of one machine mean one tool.

**Cost to change.** `src/rotary/before.rs`, `run_indexed_after` in `src/rotary/run.rs`, `kept` in `src/rotary/compare.rs`, and `Shape::Chamfer` in `src/tools.rs`. The tests are in `tests/indexed_before.rs`, `tests/indexed_cut_off.rs`, `tests/indexed_command.rs` and `src/tools_tests.rs`.
