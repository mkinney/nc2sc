//! The English texts of `src/offsets.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("offsets.g54_with_p", "G54 with a P: no fact says what it selects on fanuc (G54.1 P is the additional work offset); gcode-sim took it as an offset of its own"),
    ("offsets.not_work_offset", "G{code} is not a work offset in the facts of {name}"),
    ("offsets.needs_whole_p", "G{code} needs a whole P from 1 to {high} on {name}"),
    ("offsets.p_over_48", "G54.1 with a P over 48: only a control with the option of 300 work offsets has it (D74F-0210 p.106)"),
];
