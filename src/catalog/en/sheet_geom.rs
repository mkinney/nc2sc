//! The English texts of `sheet/src/geom.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.geom.arc_cannot_full_circle", "an R arc cannot be a full circle (its end is its start)"),
    ("sheet.geom.less_half_distance_end", "R{r} is less than half of the distance to the end ({half} mm)"),
    ("sheet.geom.arc_no_radius", "an arc of no radius"),
];
