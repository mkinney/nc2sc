//! The English texts of `src/deviation.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("deviation.region_needs_xmin_xmax", "a region needs xmin < xmax and ymin < ymax"),
];
