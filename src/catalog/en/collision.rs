//! The English texts of `src/collision.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("collision.place", "at X{x} Y{y} Z{z} (mm)"),
    ("collision.material_goes_above_flutes", "T{tool}: the material goes {depth} mm above the flutes, into the shank, {at}"),
    ("collision.holder_goes_into_stock", "T{tool}: the holder goes into stock, {depth} mm deep {at}"),
    ("collision.goes_into_fixture_below", "T{tool}: the {what} goes into fixture {n}, {depth} mm below its top, with the tool axis {at}"),
];
