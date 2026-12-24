//! The English texts of `src/mach_modes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("mach_modes.g59_p0_selects_machine", "G59 P0 selects machine coordinates: later moves are not where gcode-sim shows them"),
    ("mach_modes.not_work_offset_facts", "G{code} is not a work offset in the facts of {name}"),
    ("mach_modes.needs_whole_from", "G{code} needs a whole P from {low} to {high} on {name} ({page})"),
    ("mach_modes.r_with_no_axis", "R with no X, Y or Z in G{code}: no fact says if {control} drills on it; gcode-sim drilled no hole and kept R for the next one"),
    ("mach_modes.cycle_no_axis_mach3", "G{code} in a block with no X, Y or Z: Mach3 gives an error (Using Mach3Mill 1.84, p.10-26); no hole is simulated"),
    ("mach_modes.cycle_no_axis_mach4", "G{code} in a block with no X, Y or Z: the Mach4 mill guide has no rule for it, so it is not known if the control drills; no hole is simulated"),
    ("mach_modes.beside_g50_1_mirror_off", "X, Y or Z beside G50.1 (mirror off): no fact says that it is a move"),
    ("mach_modes.beside_g28_g30_g53", "G{code} beside G28, G30 or G53 is not simulated"),
    ("mach_modes.arc_no_end_centre", "an arc with R or P and no end or centre word: not simulated"),
    ("mach_modes.rules_not_simulated", "its rules on {control} are not simulated"),
    ("mach_modes.feed_move_without_g93", "a feed move without F in G93: {name} needs it in each one ({page})"),
];
