//! The English texts of `src/block_codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("block_codes.and", " and "),
    ("block_codes.not_one_decimal_code", "`{code}` is not a code with one decimal at most: it is not run, and later moves may be wrong"),
    ("block_codes.motion_cancels_cycle", "{codes} in one block: the motion code can cancel the cycle, so neither is run"),
    ("block_codes.one_modal_group", "{names} in one block are of one modal group: the control refuses the block or keeps only the last of them, so none of them is run as written"),
    ("block_codes.one_group_not_known", "{names} in one block are of one modal group, and no fact says what the control does with them: none of them is run as written"),
    ("block_codes.colon_number_skipped", "a number after `:` may be the program number, but no fact says so: `{line}` is skipped"),
    ("block_codes.tape_mark_skipped", "a `%` with more on its line is not taken as the tape mark: `{line}` is skipped"),
    ("block_codes.no_print_skipped", "characters that do not print, alone on a line: `{line}` is skipped"),
];
