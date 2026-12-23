//! The English texts of `src/sinumerik.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sinumerik.p_172_g70_g700_inch", "{doc} p.172: G70 and G700 are inch, G71 and G710 are millimetre"),
    ("sinumerik.p_163_p_166_ac_absolute", "{doc} p.163 and p.166: AC() is absolute and IC() incremental, for its own word only"),
    ("sinumerik.p_203_incremental_from_arc", "{doc} p.203: I, J and K are incremental from the arc start; a zero may be left out"),
    ("sinumerik.p_26_negative_cr_arc", "{romi} p.26: a negative CR is an arc over 180 degrees; an arc with a centre and no end point is a full circle"),
    ("sinumerik.p_27_turn_number_full", "{romi} p.27: TURN is the number of full circles before the arc to the end point; {doc} p.218: 0 to 999"),
    ("sinumerik.p_158_g53_g153_supa", "{doc} p.158: G53, G153 and SUPA suppress the work offset in their own block; G500 turns it off"),
    ("sinumerik.p_67_m6_loads_tool", "{doc} p.67: M6 loads the tool that T selected, with the offset that D selected; p.1098: D0 turns the tool offsets off"),
    ("sinumerik.p_63_plane_g17_g19", "{doc} p.63: the plane (G17 to G19) decides the axis of the tool length, and it is G18 at power-on"),
    ("sinumerik.no_fact_gives_number", "{doc}: no fact gives a number for the arc radius check; gcode-sim takes LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius)"),
    ("sinumerik.not_simulated_another_cutting", "D{d} not simulated: another cutting edge than D1 can have another length, so later moves may be shifted"),
    ("sinumerik.without_whole_number", "{name} without a whole number"),
    ("sinumerik.ac_ic", "{name} with AC() or IC()"),
    ("sinumerik.two_words_block", "two {name} words in one block"),
    ("sinumerik.axis_word_axes_only", "{name} axis word (3 axes only)"),
    ("sinumerik.subprogram_call", "L (subprogram call)"),
    ("sinumerik.word_not_interpreted", "{name} is not interpreted by gcode-sim, it may move the tool"),
    ("sinumerik.block_not_simulated", "{text}: the block is not simulated"),
    ("sinumerik.block_group_block_not", "G{o} and G{g} in one block are of one group: the block is not simulated"),
    ("sinumerik.g64_rounds_corners_amount", "G64 rounds corners by an amount that the control decides: gcode-sim shows them sharp"),
    ("sinumerik.cutter_compensation_g41_g42", "cutter compensation (G41/G42) is not applied: the path is simulated as programmed"),
    ("sinumerik.not_simulated_selects_work", "G{g} not simulated: it selects a work offset on the 828D and shifts the zero on the 840D and the ONE"),
    ("sinumerik.g_not_interpreted", "G{g} is not interpreted by gcode-sim: it may move the tool"),
    ("sinumerik.m_not_interpreted", "M{m} is not interpreted by gcode-sim: the machine decides what it does, and it may move the tool"),
    ("sinumerik.not_simulated_may_move", "`{shown}` is not simulated: it may move the tool, or shift the moves after it"),
];
