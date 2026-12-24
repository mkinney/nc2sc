//! The English texts of `src/reach/might.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("reach_might.past_limit", "outside the travel of the machine: {axis} can go to {at}, {by} mm past the limit {limit} (machine position, mm): {why}"),
    ("reach_might.too_long", "{axis} can go to {at}, and the program then needs {extent} mm: more than the travel of {length} mm: {why}"),
    ("reach_might.in_doubt", "possibly too far: {text}"),
];
