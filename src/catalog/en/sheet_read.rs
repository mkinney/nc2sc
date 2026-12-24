//! The English texts of `sheet/src/read.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.program_ends_cutting", "the program ends with the cutting on"),
    ("sheet.read.length_before_g20_g21", "a length before G20 or G21: taken as mm, the control may take inches"),
    ("sheet.read.cannot_read", "`{raw}` cannot be read"),
    ("sheet.read.macro_statement_value_block", "a macro statement or value: the block is not read"),
    ("sheet.read.block_operator_can_switch", "a block that the operator can switch off (/): taken as on"),
    ("sheet.read.two_words_block", "two {letter} words in one block"),
    ("sheet.read.not_code_known_block", "{raw} is not a code that is known; the block is not read"),
    ("sheet.read.cutting_goes_off_block", "the cutting goes on or off in a block with a move: which comes first is not known"),
    ("sheet.read.axis_words_beside_g28_1", "axis words beside G28.1 or G30.1: if they move the head is not known"),
    ("sheet.read.second_work_offset_where", "a second work offset: where it is on the sheet is not known, both are taken as one"),
    ("sheet.read.not_interpreted", "{letter}{number} is not interpreted"),
];
