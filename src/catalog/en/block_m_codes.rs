//! The English texts of `src/block_m_codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("block_m_codes.one_m_code", "{names} in one block: this control takes one M code in a block, and no fact says what it does with more; give each a block of its own"),
    ("block_m_codes.orient_beside_start", "{names} in one block: no fact says which of them runs last, so the spindle may stand still after it; give each a block of its own"),
];
