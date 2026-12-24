//! The English texts of `src/shared_p.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("shared_p.no_cut", "one P for {one} and {two}: no fact says which of them takes it; the simulated cut is the same; write them in two blocks"),
    ("shared_p.offset_or_g64", "the P may be the number of the work offset G54.1 or the tolerance of G64: gcode-sim took it for G54.1; write them in two blocks"),
    ("shared_p.turns_or_code", "one P for the turns of the arc and {code}: no fact says which of them takes it; write them in two blocks"),
    ("shared_p.turns_not_whole", "the P of an arc is its count of turns, a whole number from 1 up"),
    ("shared_p.length_not_whole", "`{word}` is not the number of a length offset, which is a whole number from zero up: the length of the tool is not known"),
    ("shared_p.reference_2_to_4", "`{word}` beside G30: the facts of this control name the reference points P2, P3 and P4 only"),
    ("shared_p.reference_not_whole", "`{word}` beside G30 is not the number of a reference point, which is a whole number from 1 up"),
];
