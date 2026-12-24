//! The English texts of `src/sinumerik_motion.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sinumerik_motion.axis_centre_words_dwell", "axis or centre words in a dwell block (G4)"),
    ("sinumerik_motion.axis_centre_words_beside", "axis or centre words beside M6: no fact gives their order"),
    ("sinumerik_motion.axis_words_no_motion", "axis words with no motion mode in force"),
    ("sinumerik_motion.cr_turn_outside_arc", "I, J, K, CR or TURN outside an arc"),
    ("sinumerik_motion.arc_incremental_move_g53", "an arc or an incremental move with G53, G153 or SUPA"),
    ("sinumerik_motion.move_not_simulated", "{text}: the move is not simulated"),
    ("sinumerik_motion.program_text_after_m2", "program text after M2, M17 or M30: not run"),
    ("sinumerik_motion.move_after_d0_tool", "a move after D0: the tool length is not applied, so the tool tip is not at the programmed place"),
    ("sinumerik_motion.move_after_g500_no", "a move after G500: no work offset is applied, so the tool is not at the programmed place of the part"),
    ("sinumerik_motion.move_g18_plane_power", "a move in G18 (the plane at power-on) or G19: the control applies the tool length along Y or X there, unless a setting keeps it along Z; gcode-sim took Z"),
    ("sinumerik_motion.incremental_from_unknown_position", "incremental {axis} from an unknown position"),
    ("sinumerik_motion.arc_from_position_not", "arc from or to a position that is not known"),
    ("sinumerik_motion.turn_not_whole_number", "TURN is not a whole number from 0 to 999"),
    ("sinumerik_motion.cr_turn_arc_no", "CR with I, J, K or TURN in one arc: no fact covers it"),
    ("sinumerik_motion.not_centre_word", "{normal} is not a centre word of G{plane}"),
    ("sinumerik_motion.arc_neither_cr_nor", "arc with neither CR nor a centre word"),
    ("sinumerik_motion.turn_arc_ends_where", "TURN on an arc that ends where it starts: no fact says if the last circle is added"),
    ("sinumerik_motion.end_too_far", "the end is more than {max_coord_mm} mm from zero: the block is not simulated"),
];
