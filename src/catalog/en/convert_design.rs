//! The English texts of `convert/src/design.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("convert.design.machined_stock", "Machined stock"),
    ("convert.design.no_shape", "{index}. {op} (T{tool}, no shape)"),
    ("convert.design.writing_cut_result", "Writing the cut result"),
    ("convert.design.writing_toolpath", "Writing the toolpath"),
];
