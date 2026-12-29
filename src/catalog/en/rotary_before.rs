//! The English texts of `src/rotary/before.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.before.too_many", "at most {max} programs can come before the last one (--before)"),
    ("rotary.before.same_name", "two programs have the name {name}, and the report could not tell them apart: give one of them another name"),
];
