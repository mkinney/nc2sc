//! The English texts of `sheet/src/tabs.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.tabs.leaves_tab", "cut {cut} leaves a tab of {wide} mm: the piece stays on the sheet, and is not in the list of parts"),
    ("sheet.tabs.marks_loose_piece", "cut {n} marks a piece that earlier cuts already let go: it may have moved or dropped; mark it first"),
    ("sheet.tabs.marks_nothing", "cut {n} marks nothing: it is off the sheet or on earlier cuts"),
    ("sheet.tabs.runs_mark", "{count} runs of the beam are under --cut-power: they mark the sheet and cut no edge"),
];
