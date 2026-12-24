//! The English texts of `sheet/src/read/beam.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.beam.dwell_s0", "a dwell with S0, and the cut starts in the same place: the beam is off in the dwell, so it pierces nothing"),
    ("sheet.read.beam.dwell_m3_in_cut", "a dwell with M3 in a cut: the beam burns on in one place"),
    ("sheet.read.beam.dwell_m3_g0", "a dwell with M3 in the motion mode G0: the beam is off, so it pierces nothing (G1 must come before the dwell)"),
    ("sheet.read.beam.dwell_m4", "a dwell with M4: the beam is off while the head stands, so it pierces nothing (M3 burns in a dwell)"),
    ("sheet.read.beam.stop_m3", "the program stops with M3 in force in a feed mode: the beam may burn on in one place"),
    ("sheet.read.beam.ends_armed", "the program ends with M3 or M4 in force and no M5, M2 or M30: the next feed move, also one by hand, turns the beam on"),
    ("sheet.read.beam.feed_s0", "a feed move with S0: the beam is off and nothing is cut (the first of them)"),
    ("sheet.read.beam.z_feed_in_cut", "a feed in Z only in a cut: the beam burns on in one place"),
    ("sheet.read.beam.z_feed_unknown", "a feed in Z only with the beam on, from a height that the program does not give: if Z moves, the beam burns in one place"),
    ("sheet.read.beam.more_refused", "Grbl refuses {count} more blocks for this rule than are named here: the picture shows them as if they were run"),
];
