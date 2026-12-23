//! The English texts of `src/grblhal_block.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("grblhal_block.error_grblhal_runs_nothing", "{fault}: an error on grblHAL, and gcode-sim runs nothing of the block"),
    ("grblhal_block.arc_no_end_centre", "an arc with R or P and no end or centre word"),
    ("grblhal_block.feed_move_no_feed", "a feed move with no feed rate F"),
    ("grblhal_block.axis_words_block_g80", "axis words in the block of G80: no grblHAL fact says if they move the tool"),
    ("grblhal_block.block_code_takes_axis", "G{code} in one block with a code that takes the axis words: the cycle has no hole to drill, and no grblHAL fact says what it does"),
    ("grblhal_block.word_block_drills_no", "the word {letter} of G{code} in a block that drills no hole: the grblHAL document does not say what it does"),
    ("grblhal_block.p_or_e", "P or E"),
    ("grblhal_block.l0_with_e", "L0 with E"),
    ("grblhal_block.above_zero", "a Q above zero with this L"),
    ("grblhal_block.e_and_q", "E and Q"),
    ("grblhal_block.zero_more", "a P of zero or more"),
    ("grblhal_block.p0_p1", "P0 or P1"),
    ("grblhal_block.whole_from", "a whole L from 0 to 4"),
    ("grblhal_block.pin_number_in_p", "a pin number in P"),
    ("grblhal_block.pin_number_in_e", "a pin number in E"),
    ("grblhal_block.needs", "{letter}{code} needs {need}"),
];
