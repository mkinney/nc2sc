//! The English texts of `sheet/src/wire/read/block.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.wire.read.block.unit_not_the_option", "the program sets another unit than --units"),
    ("sheet.wire.read.block.unit_is_a_setting", "{code}: the unit is a setting of this control, and no fact names this code for it; give --units"),
    ("sheet.wire.read.block.code_not_read", "{code} is not read for this control"),
    ("sheet.wire.read.block.other_control", "{code} is known from the manual of the other Sodick control only: taken as no move here too"),
    ("sheet.wire.read.block.one_group", "{both}: only one of them can be in force; the block is not read"),
    ("sheet.wire.read.block.offset_comes_late", "{code} is the first work offset of the program and comes after a move: where that work offset lies to the one before it is not known, so neither is the place of what follows; put it before the first move"),
    ("sheet.wire.read.block.not_words", "the line is no block of words (a variable, a macro, a routine or a flag): it is not read"),
    ("sheet.wire.read.block.wire_beside_move", "T90 or T91 in a block with X or Y: which comes first is not known"),
    ("sheet.wire.read.block.wire_leans", "{what}: the wire leans here (taper or four-axis cutting). Only two-axis cutting with an upright wire is read, so the top and the bottom of the part are not checked and the pieces shown are wrong"),
    ("sheet.wire.read.block.condition_number", "the C word is not the number of a condition"),
    ("sheet.wire.read.block.no_decimal_point", "no decimal point in {words}: the control can read it in its smallest unit, and whole units are taken here; write the decimal point"),
    ("sheet.wire.read.block.corner_rounding", "R (automatic rounding of the corner) is not read yet: the corner stays sharp here"),
];
