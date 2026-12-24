//! The English texts of `src/subprogram_skip.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("subprogram_skip.no_m99", "O{n} has no M99"),
    ("subprogram_skip.subroutine_defined_inside_not", "a subroutine defined inside {target}: not allowed"),
    ("subprogram_skip.no_endsub", "{target} has no endsub"),
    ("subprogram_skip.program_text_after_closing", "program text after the closing %: not run"),
    ("subprogram_skip.slash_before_start", "a / before the start of a subprogram, but not before each of its blocks: with the block delete switch on, the control runs them in the main program, and gcode-sim did not check that"),
];
