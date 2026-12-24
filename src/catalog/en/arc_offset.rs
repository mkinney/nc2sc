//! The English texts of `src/arc_offset.rs`; the rules are in catalog/en.rs. Provenance: our own
//! wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("arc_offset.shape_not_known", "the arc starts at a {axis} of another work offset, so its shape depends on the distance between the two offsets, which the program does not give: move {axis} in the new work offset before the arc"),
    ("arc_offset.slope_not_known", "the helix starts at a {axis} of another work offset, so its slope depends on the distance between the two offsets, which the program does not give; the cut is shown with the two offsets as one zero"),
];
