//! The English texts of `src/modal_groups.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("modal_groups.and", " and "),
    ("modal_groups.not_one_decimal_code", "`{code}` is not a code with one decimal at most: it is not run, and later moves may be wrong"),
    ("modal_groups.motion_cancels_cycle", "{codes} in one block: the motion code can cancel the cycle, so neither is run"),
    ("modal_groups.one_modal_group", "{names} in one block are of one modal group: the control refuses the block or keeps only the last of them, so none of them is run as written"),
    ("modal_groups.one_group_not_known", "{names} in one block are of one modal group, and no fact says what the control does with them: none of them is run as written"),
    ("modal_groups.colon_number_skipped", "a number after `:` may be the program number, but no fact says so: `{line}` is skipped, and no M98 finds it; write the number with an O"),
    ("modal_groups.tape_mark_skipped", "a `%` with more on its line is not taken as the tape mark: `{line}` is skipped"),
    ("modal_groups.no_print_skipped", "characters that do not print, alone on a line: `{line}` is skipped"),
];
