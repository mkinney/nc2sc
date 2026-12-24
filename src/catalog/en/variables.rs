//! The English texts of `src/variables.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("variables.option_fanuc", "variables #150 to #199 and #550 to #999 are an option of the control: check that the machine has it"),
    ("variables.option_haas", "variables #147 to #199 are reserved for probe values on a control with the probe option, and probing may change them: check the machine, or use others"),
    ("variables.no_value", "#{n} has no value: the program must set it first"),
    ("variables.not_free", "#{n} is a system variable, or not one for free use, or not read yet, on this control"),
];
