//! The English texts of `src/arc_doubt.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("arc_doubt.fanuc", "start and end radii differ by {by} mm: parameter 3410 of the control sets how much is allowed, and more is an alarm. gcode-sim cut a spiral"),
    ("arc_doubt.not_known", "start and end radii differ by {by} mm: how much {control} allows is not known; it may stop with an alarm. gcode-sim cut a spiral"),
];
