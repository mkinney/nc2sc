//! The English texts of `sheet/src/field.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.field.sheet_no_size", "the sheet has no size"),
    ("sheet.field.sheet_resolution_too_large", "a sheet of {x} by {y} mm at a resolution of {cell} mm is too large: use a larger --res"),
    ("sheet.field.cuts_need_more_points", "the cuts need more points than fit at a resolution of {cell} mm: use a larger --res"),
];
