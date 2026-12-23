//! The English texts of `src/grblhal.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("grblhal.grblhal_document_does_not", "the grblHAL document does not give {codes} to a mill without a plugin: the control may refuse it, or do something that is not simulated"),
    ("grblhal.needs_z_and_r", "G{code} needs Z and R on grblHAL"),
    ("grblhal.g53_must_g0_g1", "G53 must be with G0 or G1 and an axis word in its block on grblHAL"),
    ("grblhal.peck_depth_above_zero", "a peck depth Q above zero"),
    ("grblhal.dwell_time", "a dwell time P"),
    ("grblhal.cycle_needs", "G{code} needs {need} on grblHAL"),
];
