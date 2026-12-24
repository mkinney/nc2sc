//! The English texts of `src/m_codes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("m_codes.output", "M{code} switches an output of {control}: what is connected to it is not in the program. Check that it moves nothing"),
    ("m_codes.orient", "M19: no fact names it for {control}. gcode-sim takes it to turn the spindle to an angle, as on other controls: check it"),
    ("m_codes.acts", "M{code} is not run: on {control} it can move the tool or the part, or change which blocks run, so what comes after it is not checked"),
    ("m_codes.named", "M{code} is not run: a manual page of {control} names it, but gcode-sim does not follow what it does. Check it, and what comes after it"),
    ("m_codes.unknown", "M{code} is not run: no fact says what it does on {control}. It may move the tool or change which blocks run: check it in the manual of the machine"),
];
