//! The English texts of `src/transform_tell.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("transform_tell.path_turned_degrees_about", "the path is turned by {angle} degrees about X{x} Y{y} mm"),
    ("transform_tell.path_scaled_mirror_about", "the path is scaled by {by} (X, Y, Z; -1 is a mirror) about {centre} mm"),
    ("transform_tell.radius_from_work_zero", "X is a radius from work zero and Y an angle in degrees"),
];
