//! The English texts of `src/motion.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("motion.more_from_zero_move", "{axis} is more than {max_coord_mm} mm from zero: the move is not simulated"),
    ("motion.more_moves_arc_many", "more than {max} moves (an arc is many): the program is not simulated from here on"),
];
