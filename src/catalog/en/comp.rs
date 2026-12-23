//! The English texts of `src/comp.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("comp.chord_tolerance_not_above", "the chord tolerance is not above zero: the arc is not simulated"),
    ("comp.arc_needs_more_chords", "the arc needs more than {max_chords} chords to stay within {chord_mm} mm of it: not simulated"),
    ("comp.move_no_travel_while", "a move with no travel in X or Y while compensation is on"),
    ("comp.inside_arc_radius_not", "an inside arc of radius {arc_radius} mm is not larger than the compensation radius {radius} mm: the tool would gouge"),
    ("comp.path_turns_back_itself", "the path turns back on itself while compensation is on"),
    ("comp.inside_corner_no_room", "an inside corner has no room for the compensation radius {radius} mm: the tool would gouge"),
];
