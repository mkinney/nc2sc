//! The English texts of `src/cycle_hold.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_hold.repeat_not_sure", "L (repeat) in a cycle not simulated: the grblHAL document is not sure of it"),
    ("cycle_hold.no_repeat_word", "{word} in G{code}: no fact says what it does on this control, whose repeat count is {count}"),
    ("cycle_hold.not_whole", "the repeat count {word} is not a whole number from zero up"),
    ("cycle_hold.zero_not_allowed", "a repeat count of 0 ({word}0): {control} does not allow it"),
    ("cycle_hold.k0_not_known", "K0 in a cycle: no fact says what it does on this control"),
    ("cycle_hold.incremental_from_unknown", "incremental {axis} from an unknown position"),
    ("cycle_hold.hole_incremental", "the {axis} of this hole is incremental"),
    ("cycle_hold.hole_without", "this hole has no {axis}"),
    ("cycle_hold.axis_of_zero_count", "{what}, and the {axis} before it is in a block with a repeat count of 0: no fact says if the control keeps it; give {axis} in this block, in G90"),
];
