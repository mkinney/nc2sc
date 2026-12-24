//! The English texts of `src/length_cancel.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("length_cancel.cut_at_z", "a cut after line {from} cancelled the tool length offset (G49 or H0) and Z was given again: the tool is lower than shown by its length. Take the offset again with G43 before the move of Z"),
    ("length_cancel.cut_unsure", "a cut after line {from} cancelled the tool length offset (G49 or H0), and no G43 since: the height of the tool may not be the one shown"),
    ("length_cancel.cut_unsure_okuma", "a cut after line {from} cancelled the tool length offset (G53 or H0), and no G56 since: the height of the tool may not be the one shown"),
    ("length_cancel.other_number", "T{tool} takes the length offset H{h}: check that this offset holds the length of T{tool}"),
];
