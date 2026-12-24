//! The English texts of `src/repeat.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("repeat.m66_with_l_q", "M66 with L or Q in a block of {cycle}: they can be those of M66 or of the cycle"),
    ("repeat.zero_in_travel_check", "a cycle with a repeat count of 0: no fact says if the tool goes to its X and Y, so the travel check takes it to go there"),
    ("repeat.zero_from_unknown", "incremental {axis} in a cycle with a repeat count of 0, from a position that is not known: give {axis} in G90"),
];
