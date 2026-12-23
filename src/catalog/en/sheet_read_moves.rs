//! The English texts of `sheet/src/read/moves.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.moves.g28_g30_kerf_offset", "G28 or G30 with the kerf offset on is an alarm on the control"),
    ("sheet.read.moves.g28_g30_cutting_head", "G28 or G30 with the cutting on: the head cuts to a place that is not known"),
    ("sheet.read.moves.axis_words_no_motion", "axis words with no motion code"),
    ("sheet.read.moves.below_top_sheet_cutting", "Z is below the top of the sheet with the cutting on: the head hits the sheet"),
    ("sheet.read.moves.more_km_from_zero", "more than 1 km from zero"),
    ("sheet.read.moves.move_from_position_not", "a move from or to a position that is not known"),
    ("sheet.read.moves.rapid_cutting_head_leaves", "a rapid in Z with the cutting on: the head leaves its cut height"),
    ("sheet.read.moves.arc_word_not_interpreted", "an arc with a P, L or K word is not interpreted"),
    ("sheet.read.moves.arc_also_them_holds", "an arc with R and also I or J: which of them holds is not known"),
    ("sheet.read.moves.arc_no_end", "an arc with neither X nor Y: the control refuses it"),
    ("sheet.read.moves.arc_no", "an arc with no I, J or R"),
    ("sheet.read.moves.centre_more_km_from", "the centre is more than 1 km from zero"),
    ("sheet.read.moves.start_end_radii_differ", "the start and end radii differ by {by} mm: the control refuses the arc"),
];
