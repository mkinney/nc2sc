//! The English texts of `src/labels.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("labels.label_more_five_digits", "an O label of more than five digits, leading zeros included: PathPilot does not take it"),
    ("labels.defined_twice_program", "{label} is defined twice in this program"),
    ("labels.program_defines_more_labels", "the program defines more than {max_labels} O labels, the most that are read"),
];
