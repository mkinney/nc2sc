//! The English texts of `convert/src/options.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("convert.options.must_text", "must be text"),
    ("convert.options.must_object", "must be an object"),
    ("convert.options.unknown_control", "`{given}`: use one of {all}"),
    ("convert.options.use_program_inch", "`{given}`: use program, mm or inch"),
    ("convert.options.must_number", "must be a number"),
    ("convert.options.must_from", "must be from {min_cell_mm} to {max_cell_mm} mm"),
    ("convert.options.must_above_below_degrees", "must be above 0 and below 180 degrees"),
    ("convert.options.numbers_separated_commas", "`{given}`: numbers separated by commas"),
    ("convert.options.numbers_size_corners", "3 numbers (a size) or 6 (the corners), in mm"),
    ("convert.options.must_size_above", "it must have a size above 0 in X, Y and Z"),
];
