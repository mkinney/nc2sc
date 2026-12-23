//! The English texts of `src/okuma.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("okuma.not_simulated_subprogram_call", "not simulated: a subprogram call, a jump, a variable or a word that is not read: `{line}`"),
    ("okuma.not_plain_block", "not a plain block: `{line}`"),
    ("okuma.given_twice", "{letter} is given twice in `{line}`"),
    ("okuma.no_meaning_reads_may", "`{raw}` has no meaning that gcode-sim reads in `{text}`: it may change the move"),
    ("okuma.g15_g16_need_whole", "G15 and G16 need H, a whole number 0 to 200"),
    ("okuma.g56_needs_whole_number", "G56 needs H, a whole number 0 to 300"),
    ("okuma.g30_needs_p1_p32", "G30 needs P1 to P32 and no axis word"),
    ("okuma.axis_word_dwell_block", "an axis word in a dwell block (G4)"),
    ("okuma.g4_needs_time_from", "G4 needs one time from 0.01 to 99999.999 s, in F or in P"),
    ("okuma.t_needs_whole_number", "T needs a whole number 1 to 9999"),
    ("okuma.two_codes_group", "two codes of one group in `{text}`"),
    ("okuma.g30_another_motion_dwell", "G30 with another motion, dwell or work offset code"),
    ("okuma.not_code", "`{raw}` is not a code of {control}"),
    ("okuma.comment_not_closed", "a comment is not closed: `{text}`"),
    ("okuma.g20_g21_only_confirm", "G20 and G21 only confirm the control's unit, and the program names both"),
    ("okuma.block_taken_run_block", "a block with / is taken as run; the BLOCK SKIP switch can skip it"),
    ("okuma.m0_m1_can_stop", "M0 and M1 can stop the spindle (a parameter decides): taken as stopped until the next M3 or M4"),
    ("okuma.not_run_may_move", "{unread} is not run for {control}: it may move the tool or shift later moves"),
    ("okuma.cutter_compensation_g41_g42", "cutter compensation (G41/G42) is not applied: the path is simulated as programmed"),
];
