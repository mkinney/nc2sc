//! The English texts of `src/thread_mill.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("thread_mill.thread_mill_moves_straight", "a thread mill moves straight along Z in metal, which cuts across the thread: {metal}"),
    ("thread_mill.thread_mill_meets_metal", "a thread mill meets metal deeper than its thread: the hole is missing, too small or too shallow (or the boss too large): {inner}"),
    ("thread_mill.thread_mill_meets_no", "{name}: the thread mill meets no metal, so it cuts no thread"),
    ("thread_mill.thread_across_not_wholly", "{name}: the thread ({major} mm across) is not wholly inside the stock"),
    ("thread_mill.thread_mill_cuts_metal", "thread mill T{tool} cuts metal, but no helix in the XY plane makes a full turn in the metal before it leaves (turns in air do not count): it is not a whole thread"),
    ("thread_mill.arcs_cut_metal_make", "{centre}: the arcs cut metal and make no full turn in it, and they do not join a whole thread as a lead-in or a lead-out: it is not a whole thread"),
    ("thread_mill.tool_around", "T{tool} around X{x} Y{y}"),
];
