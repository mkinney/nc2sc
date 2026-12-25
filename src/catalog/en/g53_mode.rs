//! The English texts of `src/g53_mode.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("g53_mode.g91", "G53 in G91: no fact says that {control} goes to the machine position then; it may move by that distance, or not at all. Not run: the tool is taken to stay where it is. Write G90 G53"),
    ("g53_mode.g91_grbl", "G53 in G91: gcode-sim took the machine position, but the documents of this control do not say it. Write G90 G53"),
    ("g53_mode.height", "a move to the machine position {word}: how high that is over the part is not known, and gcode-sim takes the tool to be above the stock. Check it"),
];
