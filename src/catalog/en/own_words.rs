//! The English texts of `src/own_words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("own_words.not_tool_number", "`{word}` is not a tool number, a whole number from zero up: the tool is not known"),
    ("own_words.m61_needs_tool_number", "M61 needs a tool number, a whole Q from zero up: the tool in the spindle is not known"),
    ("own_words.m_not_in_facts", "M{code} is not in the facts of {name}: it may change the tool or the modes, and gcode-sim does not run it"),
    ("own_words.g_not_in_facts", "G{code} is not in the facts of {name}: gcode-sim takes it to move nothing"),
    ("own_words.g53_needs_g0_g1", "G53 with no G0 or G1 in force: mach3 needs one of them (p.128)"),
    ("own_words.g53_no_fact_mach4", "G53 with no G0 or G1 in force: no fact says if mach4 moves; gcode-sim took the move"),
    ("own_words.arc_no_end", "an arc with R or P and no end or centre word: not simulated"),
    ("own_words.axis_words_beside", "X, Y, Z or the centre of an arc beside G{code}: no fact says that it is a move on {name}, and gcode-sim runs none"),
    ("own_words.g43_1_with_motion", "G43.1 with a motion code in its block: the control refuses it (LinuxCNC p.952), and gcode-sim runs no move of it"),
    ("own_words.g43_1_xy_offset", "G43.1 with an X or Y offset is not simulated: later moves may be shifted"),
    ("own_words.g43_1_length_offset", "G43.1 sets the tool length offset in the program: gcode-sim takes it to be right for the tool, as the H of a G43"),
    ("own_words.on_straight_move", "{words} on a straight move (G0, G1, G53, G28 or G30): a corner word, or a word of a G2 or G3, and gcode-sim ran the plain straight move"),
    ("own_words.two_different_arcs", "R and I, J or K in one arc give two different arcs, {gap} mm apart: no fact says that {name} uses the R"),
    ("own_words.scaled_r_and_centre", "R and I, J or K in one arc under a scaling (G51): gcode-sim does not check that the two give one arc; use only one of them"),
    ("own_words.arcs_agree", "R and I, J or K in one arc: they agree, but {name} may refuse both"),
    ("own_words.arcs_rounded", "R and I, J or K in one arc: they agree only within the rounding of the words and are {gap} mm apart, because near a half circle a rounded R gives the centre badly. gcode-sim cut the arc of the R; {name} may cut the other one, or refuse both"),
    ("own_words.arcs_rounded_haas", "R and I, J or K in one arc: they agree only within the rounding of the words and are {gap} mm apart, because near a half circle a rounded R gives the centre badly. gcode-sim cut the arc of the I, J and K, which haas uses (Workbook p.41)"),
];
