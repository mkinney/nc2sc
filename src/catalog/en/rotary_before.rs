//! The English texts of `src/rotary/before.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.before.too_many", "at most {max} programs can come before the last one (--before)"),
    ("rotary.before.offset_at_start", "the one at the start of {program}, which names none"),
    ("rotary.before.two_tools", "T{tool} is one tool by the comments of {first} and another by those of {other}, and all the programs share the tools of one machine: give T{tool} in --tools, or correct the comments"),
    ("rotary.before.same_name", "two programs have the name {name}, and the report could not tell them apart: give one of them another name"),
];
