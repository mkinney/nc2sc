//! The English texts of `src/dwell.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("dwell.time_below_zero", "the control does not take a time below zero"),
    ("dwell.time_below_zero_unknown", "a time below zero, and no fact says what the control does"),
    ("dwell.time_not_in_range", "the time is not in the control's range, {min} to {max} s"),
    ("dwell.or", " or "),
    ("dwell.g4_without_time", "G4 without a time ({words}) on {control}"),
    ("dwell.g4_without_f", "G4 without F: no fact says how long it is"),
    ("dwell.g4_f_below_zero", "G4 with an F below zero: no fact says what the control does"),
];
