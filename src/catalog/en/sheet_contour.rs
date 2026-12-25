//! The English texts of `sheet/src/contour.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.contour.flat_lead", "cut {n} has a flat lead-in, so its part is loose just before the contour closes at X{x} Y{y}; the rest of the cut only ends the edge of the part there"),
    ("sheet.contour.leads_part", "the leads of cut {n} cross and part a piece of their own beside the contour: {piece}, {area} mm2"),
    ("sheet.contour.starts_in_notch", "cut {n} starts and ends at an inner corner of the part, X{x} Y{y}: right for a notch there. When the start is meant to lie beside the outline, the last side is not cut to its end and the part misses a wedge"),
];
