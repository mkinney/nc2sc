//! The English texts of `src/rebuild/patterns.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rebuild.patterns.row", "Row {count}x"),
    ("rebuild.patterns.grid", "Grid {count}x{count2}"),
    ("rebuild.patterns.circle", "Circle {count}x on D{diameter}"),
    ("rebuild.patterns.name", "{what} of hole {hole} (lines {from}-{to})"),
];
