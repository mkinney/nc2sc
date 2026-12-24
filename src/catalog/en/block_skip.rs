//! The English texts of `src/block_skip.rs`; the rules are in catalog/en.rs. Provenance: our own
//! wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("block_skip.taken_as_run", "a block with / is taken as run; the block delete switch of the control can skip it"),
    ("block_skip.slash_before_end", "a / before the end of the program or of a subprogram: with the block delete switch on, the control runs on into the blocks below, and gcode-sim did not check that"),
];
