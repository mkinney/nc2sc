//! The English texts of `src/body.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("body.not_number_above", "{key}: `{value}` is not a number above 0"),
    ("body.holder_given_twice", "holder= is given twice"),
    ("body.holder_not_diameter_length", "holder: `{value}` is not <diameter>x<length>[,<diameter>x<length>...]"),
    ("body.given_twice", "{key}= is given twice"),
    ("body.shank_needs_flute_cutting", "shank= needs flute=<cutting length>"),
    ("body.stickout_holder_given_together", "stickout= and holder= are given together or not at all"),
    ("body.flute_less_height_cutting", "flute= is less than the height of the cutting end, {point} mm"),
    ("body.stickout_less_cutting_length", "stickout= is less than the cutting length"),
];
