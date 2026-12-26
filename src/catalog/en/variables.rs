//! The English texts of `src/variables.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("variables.option_fanuc", "variables #150 to #199 and #550 to #999 are an option of the control: check that the machine has it"),
    ("variables.option_haas", "variables #147 to #199 (#10147 to #10199) are reserved for probe values on a control with the probe option, and probing may change them: check the machine, or use others"),
    ("variables.no_value", "#{n} has no value: the program must set it first"),
    ("variables.may_be_skipped", "#{n} is set in a line or in a call that starts with /: with the block delete switch on, the control skips it and #{n} has another value; use #{n} only in lines that start with the same /, or set it again in a line without it"),
    ("variables.not_free", "#{n} is a system variable, or not one for free use, or not read yet, on this control"),
];
