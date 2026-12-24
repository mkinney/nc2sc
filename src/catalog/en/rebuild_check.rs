//! The English texts of `src/rebuild/check.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rebuild.check.rebuild_resolution_not_simulation", "the rebuild resolution {resolution} mm is not the simulation resolution {cell} mm: run both with the same --res"),
    ("rebuild.check.report_stock_not_grid", "the report stock is not the grid of the simulation"),
    ("rebuild.check.stock_less_full_cell", "the stock is less than one full cell wide at the resolution {cell} mm, so the rebuilt model cannot be checked: use a finer --res"),
    ("rebuild.check.uncut_stock", "uncut stock"),
    ("rebuild.check.or", " or "),
    ("rebuild.check.lines_mm2_cut", "{name}, lines {from} to {to}: {area} mm2 of its cut"),
];
