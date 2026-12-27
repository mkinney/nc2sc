//! The English texts of `src/rotary/views.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.views.too_many", "the program cuts at more than {count} angles, too many for this grid ({cells} cells in all): use a coarser --res"),
];
