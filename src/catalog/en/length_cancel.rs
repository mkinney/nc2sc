//! The English texts of `src/length_cancel.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("length_cancel.cut_at_z", "a cut after line {from} cancelled the tool length offset (G49, H0 or a G43 with no H) and Z was given again: the tool is lower than shown by its length. Take the offset again with G43 before the move of Z"),
    ("length_cancel.cut_unsure", "a cut after line {from} cancelled the tool length offset (G49, H0 or a G43 with no H), and no other G43 since: the height of the tool may not be the one shown"),
    ("length_cancel.cut_unsure_okuma", "a cut after line {from} cancelled the tool length offset (G53 or H0), and no G56 since: the height of the tool may not be the one shown"),
    ("length_cancel.cut_before", "a cut with no tool length offset, and line {from} takes one with {code}: if this tool has a length too, it is not at the height shown. Take its offset before it cuts"),
    ("length_cancel.other_tool", "a cut with no {code} since the tool change: the tool length offset of line {from} was for another tool, so the height of this tool may not be the one shown. Take its own offset with {code}"),
    ("length_cancel.other_tool_at_z", "a cut with the tool length offset of another tool (line {from}): a tool change does not change the offset, so this tool is higher or lower than shown by the difference of the two lengths. Take its own offset with G43 before the move of Z"),
    ("length_cancel.after_machine", "a cut after line {from} moved Z to a machine position, which clears the tool length offset, and no G43 or H since: a parameter (P5001#6) decides if the offset comes back by itself, so the tool may be lower than shown by its length. Take the offset again with G43"),
    ("length_cancel.zero_unsure", "a cut after the G43 H0 of line {from}: our facts do not say if H0 cancels the tool length offset on this control, or takes that of the tool in the spindle, so the height of the tool may not be the one shown. Give the H of the tool, or G49"),
    ("length_cancel.no_number", "a cut after line {from} gave G43 with no H: our facts do not say which tool length offset this control takes then, so the height of the tool may not be the one shown. Give the H of the tool"),
    ("length_cancel.ended", "a cut with no {code} in this program so far, and an earlier program on the bar takes a tool length offset (line {from}): it is not sure if that offset is still in force after the end of a program on this control, or is that of this tool, so the height of the tool may not be the one shown. Take the offset of this tool with {code} before it cuts"),
    ("length_cancel.line_of", "{line} of {program}"),
    ("length_cancel.other_number","T{tool} takes the length offset H{h}: check that this offset holds the length of T{tool}"),
];
