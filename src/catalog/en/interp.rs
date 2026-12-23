//! The English texts of `src/interp.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("interp.travel_machine_not_checked", "the travel of the machine is not checked on SINUMERIK yet: its work offsets are not followed for it"),
    ("interp.tool_taken_above_stock", "the tool is taken to be above the stock at the start and after G53, G28, G30 and a tool change"),
    ("interp.macro_statement_not_simulated", "macro statement not simulated, it may move the tool: `{text}`"),
    ("interp.offsets_rotation_scaling_mirror", "G{code} (offsets, rotation, scaling, mirror or polar) not simulated: later moves may be shifted"),
    ("interp.probing_move_not_simulated", "probing move not simulated: the axes it names are unknown afterwards"),
    ("interp.not_interpreted_may_move", "G{code} is not interpreted by gcode-sim: it may move the tool"),
    ("interp.axis_words_no_motion", "axis words with no motion mode in force: the move is not simulated"),
];
