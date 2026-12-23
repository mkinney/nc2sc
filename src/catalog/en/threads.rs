//! The English texts of `src/threads.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("threads.g33_1_another_motion_code", "G33.1 with another motion code in its block: not simulated; write one of them"),
    ("threads.axis_words_after_g33_1", "axis words after G33.1 with no motion code: not simulated; write the motion code"),
    ("threads.g33_1_no_axis_word", "G33.1 with no axis word: the control refuses it"),
    ("threads.g33_1_without_pitch_above", "G33.1 without a pitch K above 0"),
    ("threads.g33_1_from_position_not", "G33.1 from or to a position that is not known"),
    ("threads.g33_1_taps_angle_not", "G33.1 with X or Y taps at an angle: not simulated; move X and Y before it"),
    ("threads.g33_1_does_not_go", "G33.1 that does not go down: not simulated"),
];
