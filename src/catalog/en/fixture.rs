//! The English texts of `src/fixture.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("fixture.fixture_must_size_above", "the fixture must have a size above 0 in X, Y and Z"),
];
