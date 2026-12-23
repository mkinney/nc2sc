//! The English texts of `src/comp_run.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("comp_run.needs_plugin_grblhal", "it needs a plugin on grblHAL"),
    ("comp_run.does_not_follow_control", "gcode-sim does not follow it on this control (mazak)"),
    ("comp_run.g41_g42_while_compensation", "G41 or G42 while compensation is on, or before the move after G40"),
    ("comp_run.cutter_compensation_g41_g42", "cutter compensation (G41/G42) is not applied: {why}; the path is simulated as programmed"),
    ("comp_run.g40_program_end_right", "G40 or the program end right after the lead-in move"),
    ("comp_run.while_compensation", "{what} while compensation is on"),
    ("comp_run.another_word_while_compensation", "another D word while compensation is on"),
    ("comp_run.while_compensation_move_after", "{what} while compensation is on, or as the move after G40"),
    ("comp_run.move_after_g40_arc", "the move after G40 is an arc"),
    ("comp_run.move_after_g40_no", "the move after G40 has no travel in X or Y"),
    ("comp_run.move_from_not_known", "a move from or to an X or Y that is not known"),
    ("comp_run.move_only_while_compensation", "a move in Z only while compensation is on, before the lead-in"),
    ("comp_run.straight_move_while_compensation", "I, J or K on a straight move while compensation is on"),
    ("comp_run.compensation_followed_g17_only", "compensation is followed in G17 only, not in G18 or G19"),
    ("comp_run.g0_after_g0_while", "G0 after G0 while compensation is on"),
    ("comp_run.offset_arc_goes_more", "the offset arc goes more than {max_coord_mm} mm from zero"),
];
