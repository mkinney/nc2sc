//! The English texts of `src/cycle_time.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_time.give_one_rate", "give one rate, or X,Y,Z, in mm/min"),
    ("cycle_time.rapid_above", "a rapid rate must be above 0 mm/min"),
    ("cycle_time.change_not_negative", "a tool change takes 0 seconds or more"),
    ("cycle_time.cutting", "cutting"),
    ("cycle_time.air_cutting", "air cutting"),
    ("cycle_time.feed_no_shape", "feed (no tool shape)"),
    ("cycle_time.rapid", "rapid"),
    ("cycle_time.tool_change", "tool change"),
    ("cycle_time.dwell", "dwell"),
];
