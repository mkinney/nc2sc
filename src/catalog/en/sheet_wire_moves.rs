//! The English texts of `sheet/src/wire/moves.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.wire.moves.zero_moves_later", "G92 after the wire has moved in the work: the zero is moved, and the program is not followed from here"),
    ("sheet.wire.moves.no_g90", "no G90 or G91 before the first X or Y: taken as G90"),
    ("sheet.wire.moves.start_not_known", "a move from a place that is not known: start with G92 X Y, or with G90 G00 X Y"),
    ("sheet.wire.moves.threaded_nowhere", "G00 with the wire threaded, from a place that is not known: it can go through the work; put the G00 before T91, or give the place with G92 X Y"),
    ("sheet.wire.moves.rapid_with_offset", "G00 with G41 or G42 on: no fact says what the wire does; put G40 in a straight cut before it"),
    ("sheet.wire.moves.arc_needs_centre", "an arc with no I or J: this control takes no other form"),
    ("sheet.wire.moves.full_circle", "an arc that ends where it starts: taken as a full circle; no fact says that this control does so"),
    ("sheet.wire.moves.radii_differ", "the start and end radii differ by {by} mm; the limit of this control is a setting, and the one used here is LinuxCNC's"),
];
