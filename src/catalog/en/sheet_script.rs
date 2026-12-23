//! The English texts of `sheet/src/script.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.script.outline", "{piece} outline"),
    ("sheet.script.plate", "{piece} plate"),
    ("sheet.script.cuts_from_sheet_made", "What {program} cuts from the sheet on {control}, made by sheet-sim {version}. Make the design with: solidcraft-cli run <this file> --save sheet.sc --out sheet.step."),
    ("sheet.script.check_found_errors_program", " The check found {errors} errors in the program: do not trust this model."),
];
