//! The English texts of `src/line_ends.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("line_ends.carriage_return_inside", "line {line} of {what} has a carriage return inside it: where the line ends is not clear, save the file with LF or CR LF line ends"),
];
