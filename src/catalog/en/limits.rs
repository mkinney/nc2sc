//! The English texts of `src/limits.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("limits.larger_mib_most_read", "{what} is larger than {mib} MiB, the most that is read"),
    ("limits.line_program_longer_bytes", "line {line} of the program is longer than {max_line_bytes} bytes, the most that is read"),
    ("limits.program", "the program"),
    ("limits.not_utf_text", "{path}: {what} is not UTF-8 text"),
];
