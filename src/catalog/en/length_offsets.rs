//! The English texts of `src/length_offsets.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("length_offsets.two_length_offsets", "T{tool} is used with the length offsets H{h1} (line {line}) and H{h}: --tool-length gives it one length, so its Z is not checked against the travel for both. Use one offset for each tool, or check the program in parts"),
];
