//! The English texts of `src/coarse.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("coarse.goes_into_stock_grid", "T{tool} goes into the stock, and the {cell} mm grid is too coarse to see it: its cuts and its rapids are not checked for sure; use a finer one"),
];
