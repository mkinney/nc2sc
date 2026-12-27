//! The English texts of `src/second_block.rs`; the rules are in catalog/en.rs. Provenance: our own
//! wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("second_block.fanuc", "`{text}` after the `;` was not run. It is no comment on fanuc: a manual says that the control passes over a `;` in the text and reads what follows in the same block (B-62684EN/02 p.358). Give each block its own line, and put a comment in round brackets"),
    ("second_block.haas", "`{text}` after the `;` was not run. A `;` is the end of a block on haas, not a comment (Workbook 2015 p.22, p.23), so the control may run it. Give each block its own line, and put a comment in round brackets"),
    ("second_block.not_known", "`{text}` after the `;` was not run, and no manual page at hand says that a `;` starts a comment on {control}. Give each block its own line, and put a comment in round brackets"),
    ("second_block.prose", "text after a `;` was taken as a comment, but on {control} only text in round brackets is one: the control may stop there"),
];
