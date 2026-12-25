//! The English texts of `sheet/src/process.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.process.must_be_above", "{name} must be above 0"),
    ("sheet.process.cut_power_laser", "--cut-power is for a laser, not for {control}"),
    ("sheet.process.tabs_not_wire", "--tabs is not read for a wire EDM control ({control}): leave it out"),
    ("sheet.process.scrap_at_not_wire", "--scrap-at is not read for a wire EDM control ({control}): leave it out"),
    ("sheet.process.a_place", "{name} takes a place x,y (mm), not `{given}`"),
    ("sheet.process.two_m_codes", "{name} takes two M codes, on and off, such as M10,M11"),
];
