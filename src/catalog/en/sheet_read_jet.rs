//! The English texts of `sheet/src/read/jet.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.jet.z_below_zero", "Z is below zero with the water on (the first time): if Z0 is the top of the sheet, the nozzle is in the sheet"),
    ("sheet.read.jet.z_feed_in_cut", "a feed in Z only in a cut with the jet on: it cuts on in one place"),
    ("sheet.read.jet.z_feed_unknown", "a feed in Z only in a cut with the jet on, from a height that the program does not give: if Z moves, the jet cuts on in one place"),
    ("sheet.read.jet.abrasive_no_water", "the abrasive starts with the water off: it stands in the closed nozzle"),
    ("sheet.read.jet.water_stops_first", "the water stops before the abrasive: the abrasive stands in the closed nozzle"),
    ("sheet.read.jet.abrasive_with_move", "the abrasive starts or stops in a block with a move: which comes first is not known"),
    ("sheet.read.jet.valve_with_dwell", "a code of the water or the abrasive in a block with a dwell: which comes first is not known, so the dwell is not in the values of the cut"),
    ("sheet.read.jet.dwell_in_cut", "a dwell in a cut with the jet on: it cuts on in one place"),
    ("sheet.read.jet.stop_water_on", "the program stops with the water on: the jet cuts on in one place"),
    ("sheet.read.jet.change_water_on", "a tool change with the water on: the jet cuts on while the tool is changed"),
    ("sheet.read.jet.g93_no_feed", "a feed move without F in G93: the standard wants an F in each one"),
    ("sheet.read.jet.move_no_abrasive", "a cutting move with the abrasive off: the water alone may not go through the sheet (for a job with water only, leave --abrasive out)"),
];
