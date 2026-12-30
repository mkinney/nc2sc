## #208 - What a report of a bar says: direction, plunges, A in feed moves, angles

Four points of the first real use of `--bar`. The others are in [208-bar-cutoff-and-sequence.md](208-bar-cutoff-and-sequence.md).

**Decided.**

| Point | Choice |
|---|---|
| A model that is the same both ways | When the part passes, the same cuts are compared again with A turning the other way. If that passes too: the note `a-direction-not-proven`, beside `a-direction` and before all other findings of the brief output. The run still passes |
| Feed plunges | When there are more than a report lists (50, and 20 on the web page and in the plugin), it lists the deepest, by the metal that the move goes through, to 0.001 mm; of equal ones the first lines. The JSON report then has a note for each tool with its count and its deepest. The brief output always has one line for each tool. The count in `warnings` and in `run.feed_plunges` is of all of them, as before |
| A in a feed move, an arc or a cycle | One error `axis-not-simulated` at the first such block, with the count of all. After each of them nothing is cut or checked until the next `G0` with an angle, and the error says so: no `a-not-known` and no `a-turns-low` for the same blocks |
| The comparison by angle | A line for each angle in the brief output: cut there or not, over-cut, under-cut, metal left, the result. The numbers are those of `bar.views` |

**The JSON report** gets `bar.model_fits_both_ways`: `true`, `false`, or `null` with no model or when the part does not pass. Nothing else is new in it.

**Why the second comparison needs no second run.** A map keeps how low the tool went over each column, with metal there or not (`src/below.rs`). So the cuts hold for both directions, and only the way that the maps are put together changes.

**Why a note and not a warning.** Nothing is wrong with such a program, and no change to it or to the options would take a warning away. The direction is asked for in every run (`a-direction`).

**A run that cannot pass by this.** The feed moves were errors before and are one now, so each program that failed still fails. The turns of A in them are not in `bar.turns`: that count is of the turns whose room is judged or is a warning ([#207](207-a-turn-heights.md)), and a run with the error is never clean.

**Dropped.** To list each plunge by its depth in the brief output: the lines and depths of the kept ones are in the JSON report.

**Cost to change.** `src/plunges.rs`, `Findings::first` in `src/found.rs`, `settle_fed_turns` in `src/rotary/words.rs`, `other_way_passes` in `src/rotary/compare.rs`, and `src/main/brief.rs`. The tests are in `tests/indexed_use.rs` and `tests/indexed_axis.rs`.
