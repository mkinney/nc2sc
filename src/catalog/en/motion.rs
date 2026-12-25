//! The English texts of `src/motion.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("motion.more_from_zero_move", "{axis} is more than {max_coord_mm} mm from zero: the move is not simulated"),
    ("motion.more_moves_arc_many", "more than {max} moves (an arc is many): the program is not simulated from here on"),
    ("motion.feed_at_unknown_z", "a feed move at an unknown Z (after a tool change, G28, G30 or G53, or with no Z yet): not simulated, and it may cut. Give a Z first"),
];
