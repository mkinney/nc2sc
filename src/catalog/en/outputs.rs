//! The English texts of `src/outputs.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("outputs.is_input", "{path} is an input, and an output of this run would have the same name: give another folder with --out"),
];
