//! The English texts of `src/lib.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("lib.issues_rule_first_listed", "{count} issues of this rule; the first {list_max} are listed"),
    ("lib.side_by", "{axis}{sign} by {by} mm"),
    ("lib.model_outside_stock_check", "the model is outside the stock on {sides}: check --stock and --model-offset"),
    ("lib.tools_list_tool_given", "tools list: the tool given as T{given} is tool T{tool}; give each tool under its own number"),
    ("lib.stock_model_needs_model", "--stock model needs --model"),
    ("lib.axes_vertical_tool_material", "3 axes with a vertical tool; one material column per XY cell (Z-dexel): no undercut, T-slot or side cutter"),
    ("lib.walls_placed_within_half", "walls are placed to within half a cell: use a resolution at most the tolerance"),
    ("lib.cutter_compensation_g41_g42", "cutter compensation (G41/G42) is applied in G17 with the radius of tool D of the tools list; each case that is not followed is an error, and a wall that is too close on the other side of the tool is not found"),
    ("lib.g10_g52_g92_macros", "G10, G52, G92, macro conditions and loops (IF, WHILE, GOTO) on controls other than FANUC and Haas, functions and system variables, probing and calls to a program in another file are not applied; each is an error"),
    ("lib.subprogram_same_program_run", "a subprogram in the same program is run (M98, Haas M97, O-word sub, and G65 on FANUC, Haas and Centroid); a finding or a move in it has the line of the subprogram"),
    ("lib.rotation_g68_mirror_g51_1", "rotation (G68), mirror (G51.1, G101), polar (G16) and scaling (G51) are applied one at a time in the XY plane, on the controls whose facts give them; any other use, also together with cutter compensation, is an error"),
    ("lib.all_work_offsets_taken", "all work offsets are taken as one zero (the program's work coordinates)"),
    ("lib.tool_taken_above_stock", "the tool is taken to be above the stock after G53, G28, G30 and a tool change; a move of X or Y to a machine position with Z below the stock top is an error"),
    ("lib.fanuc_haas_mazak_okuma", "FANUC, Haas, Mazak and Okuma may read a number without a decimal point in the smallest unit (0.001 mm): each is an error, and the run took whole units"),
    ("lib.shank_flute_length_holder", "the shank, the flute length and the holder are checked only for a tool whose line in the tools list gives them, and fixtures only as the boxes given; a holder has no upper end"),
    ("lib.feeds_speeds_not_checked", "feeds and speeds are not checked"),
    ("lib.cycle_time_estimate", "the cycle time is an estimate: rapids and tool changes take the times that you give, or assumed ones, and acceleration, the spindle and the pecks of a drilling cycle have no time"),
    ("lib.machine_travel_checked_only", "machine travel is checked only when it is given (--travel); rotary axes, the tool changer and what is on the table are not part of it"),
    ("lib.threads_not_drawn_tap", "threads are not drawn: a tap or a thread mill (tools list) is checked against its hole and pitch, 60 degree profile, and removes nothing; the hand of the thread and the spindle direction are not checked"),
    ("lib.stock_bottom_sides_below", "the stock bottom and the sides below the cut are not compared with the model"),
];
