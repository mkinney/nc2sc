//! The English texts of `src/reach.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("reach.goes_past_limit", "{axis} goes to {at}, {by} mm past the limit {limit}"),
    ("reach.outside_travel_machine_machine", "outside the travel of the machine: {places} (machine positions, mm)"),
    ("reach.used_machine_position_not", "{name} is used and its machine position is not given, so its moves are not checked against the limits: {to_give}"),
    ("reach.spindle_before_first_tool", "what is in the spindle before the first tool change (T0)"),
    ("reach.length_not_given_not", "the length of {what} is not given, so its Z is not checked against the limits: give --tool-length T{tool}=<mm>, or {name} without a Z"),
    ("reach.axis_of_tool_in", "{letter} of T{tool} in {name}"),
    ("reach.axis_in", "{letter} in {name}"),
    ("reach.goes_from_line_line", "{what} goes from {low} (line {low_line}) to {high} (line {high_line}), {extent} mm: more than the travel of {length} mm"),
    ("reach.compared_travel_size_only", "compared with the travel by size only, because the machine position is not given (--work-offset): {by_size}"),
    ("reach.g53_positions_not_checked", "G53 positions are not checked: --travel gives lengths, not machine positions (give 6 numbers)"),
    ("reach.moves_from_return_level", "Z moves on from the return level of a cycle (G98), the higher of two levels of different work offsets or tools, and which one that is is not known without the machine position of both: write an absolute Z after the cycle, or give each --work-offset with its Z"),
];
