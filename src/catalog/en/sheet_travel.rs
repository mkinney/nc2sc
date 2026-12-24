//! The English texts of `sheet/src/travel.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.travel.line", "line {first}"),
    ("sheet.travel.lines", "lines {first} to {last}"),
    ("sheet.travel.feed_moves_cutting_off", "feed moves with the cutting off ({lines}): nothing is cut"),
    ("sheet.travel.slow_way", "feed moves with the cutting off ({lines}): taken as a slow way to or from a contour (G0 is faster)"),
];
