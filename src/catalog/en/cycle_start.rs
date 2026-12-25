//! The English texts of `src/cycle_start.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_start.not_known", "the cycle starts below R: no fact says that this control first goes up to R"),
    ("cycle_start.lower_path", "the cycle starts below R: no fact says whether this control goes up to R before it moves in X and Y. gcode-sim ran the lower path, X and Y first. Go up to R in a block before the cycle"),
];
