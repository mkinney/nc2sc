//! The English texts of `src/catalog/names.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("catalog.names.error", "Error"),
    ("catalog.names.warning", "Warning"),
    ("catalog.names.note", "Note"),
    ("catalog.names.mm", "Mm"),
    ("catalog.names.inch", "Inch"),
    ("catalog.names.drill", "drill"),
    ("catalog.names.spot_drill", "spot drill"),
    ("catalog.names.shank", "shank"),
    ("catalog.names.holder", "holder"),
    ("catalog.names.nose", "spindle nose"),
    ("catalog.names.cutter", "cutter"),
    ("catalog.names.flat", "Flat"),
    ("catalog.names.ball", "Ball"),
    ("catalog.names.bull", "Bull({radius})"),
    ("catalog.names.drill_shape", "Drill({angle})"),
    ("catalog.names.chamfer", "Chamfer({angle})"),
    ("catalog.names.chamfer_tip", "Chamfer({angle}, tip {tip})"),
    ("catalog.names.tap", "Tap({pitch})"),
    ("catalog.names.thread_mill", "ThreadMill({pitch})"),
    ("catalog.names.no_number", "NoNumber"),
    ("catalog.names.two_decimal_points", "TwoDecimalPoints"),
    ("catalog.names.no_address", "NoAddress"),
];
