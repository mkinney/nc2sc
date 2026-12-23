//! The English texts of `sheet/src/read/head.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.head.code_needs_word", "the code needs a P word"),
    ("sheet.read.head.cutting_starts_while_no", "the cutting starts while it is on: no stop before it"),
    ("sheet.read.head.cutting_starts_position_not", "the cutting starts at a position that is not known"),
    ("sheet.read.head.g41_g42_while_control", "G41 or G42 while one is on: the control needs G40 first"),
    ("sheet.read.head.g41_g42_takes_width", "G41 or G42 takes its width from the control's tool table: taken as the kerf width"),
    ("sheet.read.head.width_kerf_offset_not", "the width of the kerf offset is not known (no D, or no kerf width)"),
    ("sheet.read.head.but_kerf_edge_off", "D is {width} mm but the kerf is {kerf} mm: the edge is {off} mm off the programmed path"),
];
