//! The English texts of `src/flow_run.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("flow_run.not_followed", "a statement before this one was not followed, so no jump, condition with GOTO or loop is run from there on"),
    ("flow_run.not_in_index", "the loop is not in the list of the loops of this program"),
    ("flow_run.call_into_a_loop", "a call starts in the middle of this loop"),
    ("flow_run.path", "the program has jumps or conditions: it was simulated with the values that it sets itself, and lines that this run jumps over were not checked"),
    ("flow_run.at_limit", "the two values of the condition are the same here, and one of them comes from a function such as SQRT or ATAN: the rounding inside a control can make it a little less or more, and the condition then goes the other way. Compare with a value between two steps, as in [#1 GT 1.999], or write [ABS[#1-2.] LT 0.001] for EQ"),
    ("flow_run.jump", "a jump of GOTO, WHILE or END"),
    ("flow_run.no_end", "the program jumped back {most} times, the most that is run: it may have a loop with no end, and it is not simulated from here on"),
    ("flow_run.too_many_lines", "more than {lines} lines are run again, in loops or subprograms, the most that is run: not simulated from here on"),
    ("flow_run.too_long", "the lines, written out as often as they run, are larger than {megabytes} MiB, the most that is read: not simulated from here on"),
];
