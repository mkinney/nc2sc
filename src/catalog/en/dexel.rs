//! The English texts of `src/dexel.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("dexel.resolution_must_above", "the resolution must be above 0"),
    ("dexel.stock_must_size_above", "the stock must have a size above 0 in X, Y and Z"),
    ("dexel.cells_more_use_coarser", "{nx} x {ny} cells is more than {max_cells}: use a coarser --res"),
    ("dexel.cells_too_fine_stock", "cells of {cell} mm are too fine for a stock this far from zero in X or Y, as the numbers of an STL file are coarse there: use a --res of {finest} or more, or a work zero nearer the stock"),
];
