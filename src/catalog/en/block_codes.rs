//! The English texts of `src/block_codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("block_codes.not_offset_number", "the P beside G{code} is not the number of a work offset of this control: a whole number from 1 to {last}"),
    ("block_codes.p_of_g54_or_other", "the P beside G54 may be the number of the work offset or a word of the {what}, and no fact says which: gcode-sim took plain G54; write the work offset in a block of its own"),
    ("block_codes.smoothing", "smoothing (G64) in its block"),
    ("block_codes.kept_cycle", "cycle in force"),
    ("block_codes.dwell", "dwell in its block"),
    ("block_codes.home", "move to a reference point (G30) in its block"),
    ("block_codes.p_of_g54_1_or_arc", "the P may be the number of the work offset of G54.1 or the count of turns of the arc, and no fact says which: write G54.1 in a block of its own"),
    ("block_codes.own_cycle", "cycle in its block"),
    ("block_codes.start_and_cancel", "with G{code}, which ends it, in one block: write one of them"),
    ("block_codes.z_of_g43_or_centre", "with G43 or G44 and a Z in its block: the Z may be a move or the centre of the scaling"),
    ("block_codes.one_motion_code", "G{code} and G80 in one block: this control takes one motion code in a block, and G80 is one; the block is not run; write G80 in a block of its own before it"),
    ("block_codes.and", " and "),
    ("block_codes.two_motion_codes", "{codes} in one block with G80: no fact says which motion mode is in force after it, so the block is not run; write one of them"),
    ("block_codes.one_modal_group", "G{code} and G80 in one block are of one modal group, and no fact lets this control run both; the block is not run; write G80 in a block of its own before it"),
    ("block_codes.g80_not_alone", "a motion code after G80 in one block is run as if G80 were in a block before it: write G80 on its own line, to be sure that the control does so"),
    ("block_codes.g80_left_no_motion", "G{code} and G80 in one block leave no motion mode in force on this control: the move is not simulated; write G80 in a block of its own before it"),
    ("block_codes.axis_words_no_motion", "axis words with no motion mode in force: the move is not simulated"),
];
