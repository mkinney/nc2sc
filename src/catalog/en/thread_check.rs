//! The English texts of `src/thread_check.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("thread_check.g33_1_spindle_stopped_needs", "G33.1 with the spindle stopped{why}: it needs a turning one"),
    ("thread_check.tool_at", "T{tool} at X{x} Y{y}"),
    ("thread_check.program_does_not_give", "{name}: the program does not give the pitch (F and S must be in force; on Mazak F in G95, or f=feed or f=pitch with the tap in the tools list, a G94 for f=feed, and one H for all its cycles), so it is not checked against the tool's {want} mm"),
    ("thread_check.program_moves_each_turn", "{name}: the program moves {given} mm for each turn, and the tool's pitch is {want} mm"),
    ("thread_check.cut_spindle_stopped", "cut with the spindle stopped{why}: {metal}"),
    ("thread_check.rapid_move_cuts_stock", "rapid move cuts stock: {metal}"),
    ("thread_check.tap_feeds_into_metal", "a tap feeds into metal outside a tapping cycle, so its thread is not checked: {metal}"),
    ("thread_check.threads_checked_but_not", "T{tool}: {threads} threads are checked but not shown: the metal keeps the size it had before the thread."),
    ("thread_check.tapping_cycle_shape_not", "T{tool} is in a tapping cycle ({code}) and its shape is not a tap: it is cut as that shape, and its hole and pitch are not checked. Give it in the tools list as `{tool} tap <diameter> pitch=<pitch>`."),
    ("thread_check.no_m3_m4_since", " (no M3 or M4 since the tool change)"),
    ("thread_check.no_above_force", " (no S above 0 is in force)"),
];
