//! The English texts of `src/grid.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("grid.model_corner_more_from", "the model has a corner more than {max_coord_mm} mm from zero: check its unit, --model-scale and --model-offset"),
];
