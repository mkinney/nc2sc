//! The English texts of `sheet/src/read/groups.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.groups.both_in_one_block", "{first} and {second} in one block"),
    ("sheet.read.groups.comes_first_not_known", "{both}: which comes first is not known; the block is not read"),
    ("sheet.read.groups.they_modal_group_block", "{both}: they are of one modal group; the block is not read"),
    ("sheet.read.groups.both_use_axis_words", "{both}: both use the axis words; the block is not read"),
    ("sheet.read.groups.not_in_standard", "{code} is not in the standard that {control} follows; the block is not read"),
];
