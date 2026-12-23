//! The English texts of `sheet/src/comp.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.comp.first_move_after_g40", "the first move after G40 (or a new G41 or G42) is an arc: the control needs a line"),
    ("sheet.comp.first_move_g41_g42", "the first move with G41 or G42 on is an arc: the control needs a line"),
    ("sheet.comp.first_move_g41_g42_long", "the first move with G41 or G42 on is {length} mm long, less than the offset ({by} mm)"),
    ("sheet.comp.arc_radius_under_offset", "an arc of a radius under the offset ({by} mm): the kerf cuts into the edge"),
    ("sheet.comp.kerf_does_not_fit", "the kerf does not fit in this inside corner: the control stops here, or the kerf cuts into the edge"),
];
