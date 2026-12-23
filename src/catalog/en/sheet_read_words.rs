//! The English texts of `sheet/src/read/words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.words.word_not_interpreted_block", "the {letter} word is not interpreted in this block"),
    ("sheet.read.words.g4_needs_word", "G4 needs a P word"),
    ("sheet.read.words.g4_below_zero_alarm", "G4 with P below zero is an alarm"),
];
