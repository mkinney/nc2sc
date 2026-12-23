//! The English texts of `src/mach.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("mach.no_fact_gives_number", "no fact gives a number for the arc radius check; gcode-sim takes LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius)"),
    ("mach.p_134_follow_g90_1_absolute", "{mach3_doc} p.134: I/J/K follow G90.1 (absolute) or G91.1 (incremental); p.121: a setting of the control decides it for a program that states neither, so that is an error here"),
    ("mach.p_121_full_circle_needs", "{mach3_doc} p.121: a full circle needs a centre, and may end where it starts"),
    ("mach.p_128_g70_inch_g71", "{mach3_doc} p.128: G70 is inch and G71 is millimetre, as G20 and G21"),
    ("mach.p_129_p_134_g73_g81", "{mach3_doc} p.129 to p.134: G73, G81 to G86, G88 and G89; L repeats a cycle"),
    ("mach.p_136_g98_returns_higher", "{mach3_doc} p.136: G98 returns to the higher of the start level and R"),
    ("mach.p_116_starts_comment_does", "{mach3_doc} p.116: `//` starts a comment, and so does % at the start of a line"),
    ("mach.p_52_follow_g90_1_absolute", "{mach4_doc} p.52: I/J/K follow G90.1 (absolute) or G91.1 (incremental); no fact gives the mode at the start, so a program that states neither is an error here"),
    ("mach.p_15_arc_both_end", "{mach4_doc} p.15: an arc has both end points of its plane, and R or I/J/K, not both"),
    ("mach.p_17_g4_time_g4", "{mach4_doc} p.17: the X or U of G4 is a time, and G4 has a block of its own"),
    ("mach.p_55_g98_returns_initial", "{mach4_doc} p.55: G98 returns to the initial level, G99 to R"),
    ("mach.p_59_p_75_canned_cycles", "{mach4_doc} p.59 to p.75: the canned cycles; L repeats a cycle"),
    ("mach.p_83_setting_decides_if", "{mach4_doc} p.83: a setting decides if the T beside M6 is this tool or the next one"),
    ("mach.m47_run_program_again", "M47 (run the program again from its first line) not simulated"),
    ("mach.p_x_or_u", "P, X or U"),
    ("mach.g4_without_time_needs", "G4 without a time: {name} needs {words}"),
    ("mach.block_no_fact_says", "`//` in a block: no fact says that it starts a comment on Mach4"),
    ("mach.selected_beside_m6_setting", "T{before} was selected and T{tool} is beside M6: a setting of {name} decides which of them is loaded (p.83); gcode-sim took T{tool}"),
    ("mach.arc_without_both_needs", "an arc without both {first} and {second}: {name} needs both end points of the plane (p.15)"),
    ("mach.arc_takes_other", "R and I, J or K in one arc: {name} takes one or the other"),
    ("mach.arc_before_g90_1_g91_1", "an arc with I, J or K before G90.1 or G91.1: a setting of {name} decides if they are absolute; gcode-sim took them from the arc start; state the mode in the program"),
    ("mach.g90_1_arc_without_both", "a G90.1 arc without both {first} and {second}: no fact says where {name} takes the centre"),
    ("mach.g91_not_simulated_no", "{cycle} in G91 not simulated: no fact says where {name} measures R from"),
    ("mach.m66_block_they_can", "M66 with L or Q in a block of {cycle}: they can be those of M66 or of the cycle"),
    ("mach.not_whole_number_from", "the L of {cycle} is not a whole number from zero up"),
    ("mach.without_positive_peck_depth", "without a positive Q: the peck depth is positive on"),
    ("mach.g93_runs_no_canned", "{cycle} in G93: {name} runs no canned cycle in inverse time (p.130)"),
    ("mach.cycle_before_g98_g99", "a cycle before G98 or G99: no fact gives the return level of {name} at the start; gcode-sim took G98"),
];
