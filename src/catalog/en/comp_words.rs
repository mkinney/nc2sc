//! The English texts of `src/comp_words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("comp_words.fanuc_needs_move_block", "FANUC needs a move in X or Y in the block of G41, G42 or G40, and this block has none"),
    ("comp_words.g40_move_after_not", "I, J or K with G40, or on the move after it, is not followed"),
    ("comp_words.travel_check_move_after", "with a travel to check, a move after the lead-in starts at a position of another work offset or tool: move X, Y and Z in the work offset in force before G41 or G42"),
    ("comp_words.g40_g41_g42_more", "G40, G41 or G42 more than once in one block: they are one modal group, and the control refuses the block or keeps only the last of them"),
    ("comp_words.move_too_short_compensation", "a move is too short for the compensation radius {radius} mm at an inside corner: the tool would gouge"),
    ("comp_words.tool_change", "a tool change"),
    ("comp_words.change_from_g17_g18", "a change from G17 to G18 or G19"),
    ("comp_words.g28_g30_g53", "G28, G30 or G53"),
    ("comp_words.move_not_g0_g1", "a move that is not G0, G1, G2 or G3"),
    ("comp_words.work_offset_g54_g59_3", "a work offset (G54 to G59.3)"),
    ("comp_words.canned_cycle", "a canned cycle"),
    ("comp_words.m0_m1_m2_m30", "M0, M1, M2 or M30"),
    ("comp_words.m2_m30", "M2 or M30"),
    ("comp_words.compensation_engaged_arc", "compensation is engaged on an arc"),
    ("comp_words.lead_move_g0_pathpilot", "the lead-in move is G0, and PathPilot needs G1"),
    ("comp_words.lead_move_not_longer", "the lead-in move is not longer than the tool radius"),
    ("comp_words.lead_move_shorter_tool", "the lead-in move is shorter than the tool radius"),
    ("comp_words.move_after_g40_shorter", "the move after G40 is shorter than the tool diameter, and the control stops"),
    ("comp_words.move_after_g40_not", "the move after G40 is not longer than the tool radius"),
    ("comp_words.force_no_transform_followed", "{name} is in force, and no transform is followed with it"),
    ("comp_words.compensation_followed_g17_only", "compensation is followed in G17 only, not in G18 or G19"),
    ("comp_words.no_word_no_tool", "no D word and no tool loaded"),
    ("comp_words.no_word_tool_loaded", "no D word, and tool 0 is loaded: its radius is not known"),
    ("comp_words.no_word_g41_g42", "no D word in the G41/G42 block"),
    ("comp_words.d0_not_followed", "D0 is not followed for {control}"),
    ("comp_words.word_not_tool_number", "the D word is not a tool number"),
    ("comp_words.not_tool_tool_table", "D{number} is not a tool of the tool table (--tools), so its radius is not known"),
    ("comp_words.straight_move_while_compensation", "I, J or K on a straight move while compensation is on"),
    ("comp_words.move_goes_more_mm", "a move goes more than {max_coord_mm} mm from zero"),
    ("comp_words.lead_move_g0_haas", "the lead-in move is G0: use G1, because one Haas manual takes G0 or G1 (Workbook p.73) and the other names G1 only (96-8210 p.256)"),
    ("comp_words.lead_out_g0_haas", "the move after G40 (the lead-out) is G0: use G1, because one Haas manual takes G0 or G1 (Workbook p.73) and the other asks for the same rules as at the lead-in, so for G1 (96-8210 p.256)"),
];
