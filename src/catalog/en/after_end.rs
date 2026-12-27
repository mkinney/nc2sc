//! The English texts of `src/after_end.rs`; the rules are in catalog/en.rs. Provenance: our own
//! wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("after_end.no_call_runs", "{name} is after the end of the program, and no call runs it: it is not in the part"),
    ("after_end.not_run", "program text after the end of the program (M2 or M30): not run"),
    ("after_end.not_reached", "a GOTO of the program names this block after the end, and this run did not come to it: the lines from here on were not checked"),
    ("after_end.part_from", "the part from {raw}"),
    ("after_end.after_percent", "program text after the closing %: it was run, but no fact says if this control runs it"),
];
