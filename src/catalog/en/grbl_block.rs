//! The English texts of `src/grbl_block.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("grbl_block.and", " and "),
    ("grbl_block.both_take_axis_words", "{codes} both take the axis words of the block (error 24)"),
    ("grbl_block.no_axis_word_error", "G{code} has no axis word (error 26)"),
    ("grbl_block.g43_1_takes_only_error", "G43.1 takes only Z (error 37)"),
    ("grbl_block.g49_takes_no_axis", "G49 takes no axis word"),
    ("grbl_block.word_missing_error", "a P or L word is missing (error 28)"),
    ("grbl_block.axis_words_no_motion", "axis words with no motion mode in force (error 31 after G80)"),
    ("grbl_block.g53_needs_g0_g1", "G53 needs G0 or G1 (error 30)"),
    ("grbl_block.feed_move_no_feed", "a feed move with no feed rate F (error 22)"),
    ("grbl_block.no_code_block_uses", "no code of the block uses the word {letter} (error 36)"),
    ("grbl_block.arc_no_end_plane", "the arc has no {first} or {second}, its end in the plane (error 26 or 32)"),
    ("grbl_block.arc_no_no_error", "the arc has no R and no {first} or {second} (error 35)"),
    ("grbl_block.not_code_error", "{raw} is not a code (error 23)"),
    ("grbl_block.negative_error", "{raw} is negative (error 4)"),
    ("grbl_block.too_large_error", "{raw} is too large (error 27)"),
    ("grbl_block.fault_error_21", "{fault} (error 21)"),
    ("grbl_block.word_twice", "the word {letter} is there twice"),
    ("grbl_block.modal_group", "{named} are of one modal group"),
];
