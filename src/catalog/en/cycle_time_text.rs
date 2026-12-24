//! The English texts of `src/cycle_time_text.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("cycle_time_text.no_tool_yet", "no tool yet"),
    ("cycle_time_text.assumed", "assumed"),
    ("cycle_time_text.given", "given"),
    ("cycle_time_text.estimated", "estimated time: {total}, with rapids at {rate} mm/min ({rapid_from}, --rapid) and {change} s for a tool change ({change_from}, --tool-change)"),
    ("cycle_time_text.total", "total"),
    ("cycle_time_text.cutting", "cutting"),
    ("cycle_time_text.air", "air"),
    ("cycle_time_text.no_shape", "no shape"),
    ("cycle_time_text.rapid", "rapid"),
    ("cycle_time_text.change", "change"),
    ("cycle_time_text.dwell", "dwell"),
    ("cycle_time_text.whole_program", "whole program"),
    ("cycle_time_text.more_tools", "and {count} more tools, in the JSON report"),
    ("cycle_time_text.more_operations", "and {count} more operations, in the JSON report"),
    ("cycle_time_text.by_operation", "by operation (its first line and its name):"),
    ("cycle_time_text.longest", "the longest stretches (at most {count}):"),
    ("cycle_time_text.line", "line {line}"),
    ("cycle_time_text.lines", "lines {first} to {last}"),
    ("cycle_time_text.called_at", ", in a subprogram called at line {line}"),
    ("cycle_time_text.left_out", "what the times leave out or take for granted:"),
];
