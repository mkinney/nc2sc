//! The English texts of `src/zip.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("zip.too_large_zip_without", "{what} is too large for a zip without zip64"),
    ("zip.too_many_entries_zip", "too many entries for one zip"),
    ("zip.entry_name_too_long", "entry name `{name}` is too long"),
    ("zip.archive", "the archive"),
    ("zip.central_directory", "the central directory"),
];
