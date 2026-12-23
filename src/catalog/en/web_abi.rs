//! The English texts of `web/src/abi.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("web.abi.input_not_size_announced", "the input is not the size that was announced"),
    ("web.abi.options_not_json", "the options are not JSON: {error}"),
];
