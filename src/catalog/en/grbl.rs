//! The English texts of `src/grbl.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("grbl.facts_give_no_number", "the facts give no number for the arc radius check; gcode-sim takes LinuxCNC's limits (0.5 mm, or 0.005 mm and 0.1 % of the radius)"),
    ("grbl.p_2_g91_1_incremental_only", "{grbl_wiki} p.2: G91.1 (incremental I/J/K) is the only arc centre mode; G40 is the only cutter compensation code"),
    ("grbl.p_2_p_27_code_outside", "{grbl_wiki} p.2 and p.27: a code outside the supported list is an error (error 20); the list has no canned cycle and no M6"),
    ("grbl.p_2_only_active_tool", "{grbl_wiki} p.2: T is only the active tool number, 0 after a reset"),
    ("grbl.p_27_arc_cannot_made", "{grbl_wiki} p.27: an arc that cannot be made is an error; {radius_choice}"),
    ("grbl.p_2_p_25_follow_g90_1", "{grblhal_doc} p.2 and p.25: I/J/K follow G90.1 (absolute) or G91.1"),
    ("grbl.p_4_from_arc_start", "{grblhal_doc} p.4: I/J/K are from the arc start, also in G90; a negative R is the larger arc"),
    ("grbl.p_12_p_13_g73_g81", "{grblhal_doc} p.12 and p.13: G73, G81, G82, G83, G85, G86 and G89"),
    ("grbl.p_13_g80_goes_back", "{grblhal_doc} p.13: G80 goes back to G1"),
    ("grbl.p_15_g98_returns_before", "{grblhal_doc} p.15: G98 returns to the Z before the cycle, G99 to R"),
    ("grbl.p_17_m6_changes_tool", "{grblhal_doc} p.17: M6 changes to the tool that T selected"),
    ("grbl.grbl_no_tool_change", "Grbl has no tool change (M6): it refuses the block; gcode-sim shows the program as if the tool was changed"),
    ("grbl.the_word", "the word {letter}"),
    ("grbl.grbl_does_not_refuses", "Grbl does not have {codes}: it refuses the whole block, and gcode-sim does not run it"),
    ("grbl.grbl_refuses_whole_block", "{fault}: Grbl refuses the whole block, and gcode-sim does not run it"),
    ("grbl.g43_1_sets_tool_length", "G43.1 sets the tool length offset and moves nothing; gcode-sim takes only an offset of zero, with no motion code in the block: later moves may be shifted"),
    ("grbl.after_grbl_no_tool", "T{tool} after T{old}: Grbl has no tool change, so T{old} stays in the spindle and cuts on; use one program for each tool"),
];
