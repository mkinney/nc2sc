//! The English texts of `src/repeat.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("repeat.m66_with_l_q", "M66 with L or Q in a block of {cycle}: they can be those of M66 or of the cycle"),
    ("repeat.l_on_centroid", "L in a block of {cycle}: centroid repeats a cycle with K (p.259), and no fact gives a meaning to this L"),
    ("repeat.l_on_fanuc", "L taken as the repeat count of a cycle: fanuc counts with K, and with L only in the Series 15 program format (p.207)"),
    ("repeat.count_not_whole", "the repeat count {letter} of {cycle} is not a whole number from {from} up"),
    ("repeat.zero_in_travel_check", "a cycle with a repeat count of 0: no fact says if the tool goes to its X and Y, so the travel check takes it to go there"),
];
