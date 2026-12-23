//! The English texts of `src/mazak.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("mazak.p_48_always_incremental_from", "{matrix} p.48: I, J and K are always incremental from the arc start"),
    ("mazak.p_52_used_when_block", "{matrix} p.52: R is used when a block has R and I/J/K, but a full circle takes I/J/K; a negative R is an arc over 180 degrees; R cannot make a full circle"),
    ("mazak.p_51_parameter_f19_sets", "{matrix} p.51: parameter F19 sets how far the start and end radii may differ; no fact gives a number, so gcode-sim takes the limits of LinuxCNC (0.5 mm, or 0.005 mm and 0.1 % of the radius)"),
    ("mazak.p_40_parameter_f91_bit", "{matrix} p.40: parameter F91 bit 5 sets if a number without a decimal point is in the smallest unit or in whole units"),
    ("mazak.p_32_p_38_parameters_set", "{matrix} p.32, p.38: parameters set the plane and G90 or G91 at power-on; each axis word, and gcode-sim takes the R of a cycle so too, follows the G90 or G91 before it in the block"),
    ("mazak.p_202_cycle_number_repeats", "{matrix} p.202: in a cycle, L is the number of repeats and L0 only stores the data; in G91, R is from the initial point and Z from R"),
    ("mazak.p_204_g98_power_state", "{matrix} p.204: G98 (the power-on state) returns to the initial point, G99 to R"),
    ("mazak.p_316_g54_1_p1_p300", "{matrix} p.316: G54.1 P1 to P300 are more work offsets; no P, or P0, is P1"),
    ("mazak.p_303_g53_g91_incremental", "{matrix} p.303: G53 in G91 is an incremental move"),
    ("mazak.p_113_g4_block_dwell", "{matrix} p.113: X in a G4 block is the dwell time"),
    ("mazak.p_121_digit_tool_offset", "{matrix} p.121: a 4-digit T is a tool and an offset, an 8-digit T a tool or a group"),
    ("mazak.p_103_digit_tool_number", "{fusion} p.103: a 3-digit T is a tool number"),
    ("mazak.p_33_m3_m4_m5", "{fusion} p.33: M3, M4, M5, M6 and M19"),
    ("mazak.comma_word_corner_rounding", "a comma word (corner rounding ,R or chamfer ,C) is not simulated: the corner has another shape"),
    ("mazak.not_simulated", "{what} in `{raw}`: not simulated"),
    ("mazak.g49_moves_down_tool", "G49 moves Z down by the tool length when the control uses MAZATROL tool data (p.128): check the Z level there"),
    ("mazak.cycle_block_does_not", "R, D, K or L of a cycle in a block that does not run it (G4, G28, G30, G50.1 or G53): no fact says how it is read"),
    ("mazak.two_codes_block_use", "two codes in the block use its axis words: the block is not run"),
    ("mazak.g53_g91_incremental_move", "G53 in G91 is an incremental move on this control: write G90 G53"),
    ("mazak.g28_g30_no_axis", "G28 or G30 with no axis word: no fact says what moves"),
    ("mazak.arc_cycle_before_g17", "an arc or a cycle before G17, G18 or G19: a parameter sets the plane, G17 assumed"),
    ("mazak.axis_words_cycle_before", "axis words, or the R of a cycle, before G90 or G91: a parameter sets which one is in force, G90 assumed"),
    ("mazak.axis_words_cycle_g90", "axis words, or the R of a cycle, in G90 and in G91 in one block: the block is not run"),
    ("mazak.cycle_more_levels_tool", "D or K in a cycle (more levels of the tool, p.202-203) is not simulated"),
    ("mazak.m0_m1_cycle_block", "M0 or M1 in a cycle block holds back the hole (p.203): not simulated"),
    ("mazak.repeat_count_not_whole", "the repeat count L is not a whole number"),
    ("mazak.l0_no_fact_says", "L0 with X or Y: no fact says if the tool moves there"),
    ("mazak.cycle_z_or_r_alone", "Z or R with no X or Y in a cycle: the manual says both that it drills (p.203) and that it only stores the data (p.204); add X and Y, or L0"),
    ("mazak.kept_from_block_other", "Z or R kept from a block in the other of G90 and G91: no fact says how it is read; give both again"),
];
