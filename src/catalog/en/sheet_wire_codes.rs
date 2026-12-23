//! The English texts of `sheet/src/wire/codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.wire.codes.old_motion", "{manual}, PDF p.51 to p.53: G00 moves with the power off, G01 to G03 cut; I and J go from the start of the arc to its centre"),
    ("sheet.wire.codes.old_offset", "{manual}, PDF p.70 and p.71: G41 and G42 put the wire to the left or right of the path by the register H; G40 stands in a straight move, which ends on the programmed point"),
    ("sheet.wire.codes.old_offset_off", "the manual asks for a straight cut (G01 with X or Y) in its block"),
    ("sheet.wire.codes.old_wire", "{manual}, PDF p.63: T91 threads the wire, T90 cuts it"),
    ("sheet.wire.codes.old_position", "{manual}, PDF p.41: G92 gives the wire's place its distance from the program zero"),
    ("sheet.wire.codes.new_codes", "{manual}, PDF p.69: the motion codes, the offset, the taper codes, T90 and T91"),
    ("sheet.wire.codes.new_offset", "{manual}, PDF p.72: G41 and G42 put the wire to the left or right of the path by the register H; G40 stands in a move"),
    ("sheet.wire.codes.new_offset_off", "the manual asks for a move in its block, and no fact says what a rapid or an arc does there; use a straight cut (G01 with X or Y)"),
    ("sheet.wire.codes.new_unit", "{manual}, PDF p.105: inch or metric is a setting of the control"),
];
