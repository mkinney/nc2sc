//! The English texts of `src/rotary/height.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.height.not_judged", "the room at this turn of A (to {to}) was NOT judged, so the bar or the chuck can hit the tool: {why}. Go to a Z of the work offset, with the length offset of the tool in force, before A turns: Z{safe} or more is clear of all that turns"),
    ("rotary.height.start", "the program has not moved Z before it, so the tool is where you left it"),
    ("rotary.height.home", "Z is at the position of G{code}, which is in the control and not in the program"),
    ("rotary.height.change", "Z is where the tool change leaves it, which is not in the program"),
    ("rotary.height.lost", "a code before it took Z to a place that is not known"),
    ("rotary.height.machine", "Z is at a machine position, and how high that is over the bar is not known. To have it judged, give {missing}"),
    ("rotary.height.travel", "--travel with 6 numbers"),
    ("rotary.height.offset", "--work-offset {name}=X,Y,Z"),
    ("rotary.height.length", "--tool-length T{tool}=<mm>"),
    ("rotary.height.unnamed", "the position was written before the program named its work offset (G54), so it can be one of another offset"),
    ("rotary.height.no_length", "the Z was written with no length offset (G43) of T{tool} that is sure to be in force, so the tip can be lower by the length of the tool"),
    ("rotary.height.other_length", "the length offset in force was not taken for T{tool}, so the height of its tip is not known"),
    ("rotary.height.changed", "the length offset of T{tool} was changed after Z was written, and on this control that can move Z, or not"),
    ("rotary.height.shape", "the tool has no shape: it is not in the tools list"),
];
