//! The English texts of `sheet/src/wire.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.wire.bad_list", "{option} {given}: give each {letter} number once with its value in mm, such as {letter}001=0.165,{letter}002=0.145"),
    ("sheet.wire.negative_offset", "--offset {given}: a negative offset (the wire past the programmed edge, as for a die clearance) is not read yet; program the size with its clearance, and give the offset as a positive value"),
    ("sheet.wire.bad_unit", "--units {given}: use mm or inch"),
    ("sheet.wire.options_for_wire_only", "{options} are for a wire EDM control, not for {control}"),
    ("sheet.wire.option_names", "--offset, --units and --kerf with C numbers"),
    ("sheet.wire.limit_upright", "the wire stands upright and the kerf has one width in each pass: no taper, no lag or bow of the wire, no wider start hole"),
    ("sheet.wire.limit_approach", "how the wire comes to the first point with G41 or G42 on is a setting of the control (Approach Pattern): within one offset of that point the edge can differ from the one here"),
    ("sheet.wire.limit_slug", "a loose piece with a start hole in it is a slug, any other loose piece is a part; at a stop a loose slug is taken to be out, and a loose part to be still there; a piece that reaches the edge of the workpiece is never loose here, so a part that is cut off at the edge is not checked for a drop"),
    ("sheet.wire.limit_hole", "the program does not say where the start holes are or how wide: they are listed, not checked"),
    ("sheet.wire.limit_values", "cutting conditions, flushing, the tank and the height of the upper head (Z) are not checked"),
];
