//! The English texts of `src/found.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("found.too_many", "more than {max} findings: the program is not read further than line {line}, and the counts are those up to there"),
];
