//! The English texts of `src/functions.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("functions.angle_range", "ASIN, ACOS or ATAN of a negative value: the control may give this angle in another range, by a setting or because no page says which. Take the value without its sign, and turn the angle in the program"),
    ("functions.no_value", "the function has no value for {value}"),
    ("functions.near_step", "FIX, FUP or ROUND of {value}: that is so near to the step between two whole numbers that the control may give the other one. Add or take away a small amount in the brackets"),
    ("functions.atan_of_zeros", "ATAN of two zeros has no value"),
];
