//! The English texts of `sheet/src/cuts.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.cuts.rapid_cutting_cuts_rapid", "a rapid with the cutting on: it cuts at rapid speed"),
    ("sheet.cuts.kerf_width_not_known", "the kerf width is not known: give --kerf, or a tool comment (T1 ... - KERF 1.5)"),
];
