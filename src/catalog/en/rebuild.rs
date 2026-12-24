//! The English texts of `src/rebuild/mod.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rebuild.face", "Face"),
    ("rebuild.step", "Step"),
    ("rebuild.pocket", "Pocket"),
    ("rebuild.bore", "Bore"),
    ("rebuild.rebuilt_model_floors_holes", "rebuilt model: {floors} floors, {holes} holes, {rebuilt_mm3} mm3 removed ({simulated_mm3} simulated): {verdict}"),
    ("rebuild.pattern", "\n  pattern: {name}"),
    ("rebuild.not_rebuilt", "\n  not rebuilt: {what}"),
    ("rebuild.not_compared", "\n  WARNING, not compared: {what}"),
    ("rebuild.stops_too_many_steps", "--rebuild stops: the floor levels of this program on this grid need more than {max} steps of work, the most that is done; use a coarser --res"),
    ("rebuild.stops_index_too_large", "--rebuild stops: at one floor level, the tool paths of this program need more than {max} entries in the search index, the most that is kept; run it without --rebuild, or split the program"),
    ("rebuild.matches", "MATCHES"),
    ("rebuild.differs", "DIFFERS"),
];
