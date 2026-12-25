//! The English texts of `src/start_modes.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("start_modes.distance", "axis words before any G90 or G91: gcode-sim took G90, but {control} uses the mode that is in force, which a setting, an MDI line or the program before may have changed. Write G90"),
    ("start_modes.plane", "an arc or a cycle before any G17, G18 or G19: gcode-sim took G17, but {control} uses the plane that is in force, which a setting, an MDI line or the program before may have changed. Write G17"),
];
