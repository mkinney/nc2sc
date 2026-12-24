//! The English texts of `src/rebuild/sides.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rebuild.sides.cut_not_in_model", "the {side} side of the stock, lines {from} to {to}: a cut up to {deep} mm deep and {long} mm long that the model does not have. The cell does not divide the stock, so a cut less than {wide} mm in from this side is not in the check: use a finer --res that divides the stock (the check is as coarse as its cell, and does not see a cut that is in no column)"),
];
