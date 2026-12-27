//! The English texts of `src/work.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("work.too_much", "the cut takes more work than one run may: it ends before line {line}, and {left} moves are not simulated. A coarser grid (a larger cell) takes much less"),
    ("work.unending", "the reading of this program was ended in a loop that may have no end, so its cut is ended early too: it ends before line {line}, and {left} moves are not simulated"),
    ("work.stopped", "the run was ended before line {line}: the moves from there on are not simulated"),
];
