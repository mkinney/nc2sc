//! The English texts of `src/block_words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("block_words.once_linuxcnc", "LinuxCNC allows each letter but G and M once (p.920)"),
    ("block_words.once_pathpilot", "PathPilot allows each letter but G and M once (KB 1100MX p.1)"),
    ("block_words.once_mach3", "Mach3 allows each letter but G and M once (p.116)"),
    ("block_words.once_mach4", "Mach4 allows each letter but G once (p.10)"),
    ("block_words.once_fanuc", "FANUC takes the last one or gives alarm PS5074, by parameter 3403 bit 6 (B-64697EN/01 p.257)"),
    ("block_words.once_unknown", "no fact says which one the control uses"),
    ("block_words.motion_not_run", "the motion of the block is not run"),
    ("block_words.tool_not_known", "the tool is not known"),
    ("block_words.first_used", "gcode-sim used the first one"),
    ("block_words.comma_word", "a comma word (corner rounding ,R or chamfer ,C) is not simulated: the corner has another shape; {run}"),
    ("block_words.word_twice", "the word {words} is in the block twice: {fact}; {run}"),
    ("block_words.one_p_for_two", "one P for G54.1 and G{code}: no fact says which of them takes it, so the work offset is not known; write them in two blocks"),
];
