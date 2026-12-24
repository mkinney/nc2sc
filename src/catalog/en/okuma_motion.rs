//! The English texts of `src/okuma_motion.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("okuma_motion.axis_words_no_g0", "axis words with no G0, G1, G2 or G3 in force: a parameter decides the move"),
    ("okuma_motion.no_g90_g91_before", "no G90 or G91 before the first move: a parameter decides, G90 taken"),
    ("okuma_motion.incremental_move_right_after", "an incremental move right after G15, with G16 or in machine coordinates"),
    ("okuma_motion.feed_move_arc_machine", "a feed move or an arc in machine coordinates (H0): its path is not known"),
    ("okuma_motion.no_g15_before_first", "no G15 before the first move: the control keeps the offset used last"),
    ("okuma_motion.tool", "the tool"),
    ("okuma_motion.moves_no_tool_length", "{tool} moves in Z with no tool length offset (G56 H1 or higher) since the start, G53 or its tool change"),
    ("okuma_motion.no_g17_g18_g19", "no G17, G18 or G19 before the first arc: a parameter decides, G17 taken"),
    ("okuma_motion.together_control_refuses", "R together with I, J or K: the control refuses it"),
    ("okuma_motion.not_plane_arc", "{across_centre} is not in the plane of the arc"),
    ("okuma_motion.only_given_parameter_decides", "only one of {first} and {second} is given: a parameter decides if the control keeps or computes the other"),
    ("okuma_motion.arc_from_position_not", "arc from or to a position that is not known"),
    ("okuma_motion.r0_arc_no_zero", "R0: an arc has no zero radius"),
    ("okuma_motion.full_turn_helix_must", "a full turn with {across}: a helix must be less than one turn"),
    ("okuma_motion.full_turn_other_offset", "a full turn with {across}, whose number was written with another work offset or tool length offset: it may be a helix, which must be less than one turn; move {across} in a block before the arc"),
    ("okuma_motion.arc_from_other_offset", "an arc from a place that was written with another work offset or tool length offset: its shape is not known; move {first} and {second} in a block before the arc"),
    ("okuma_motion.less_half_distance_end", "R is {short} mm less than half the distance to the end point"),
];
