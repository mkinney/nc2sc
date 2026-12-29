//! The English texts of `sheet/src/read/end.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.read.end.not_run", "program text after the end of the program (M2 or M30): it is not run, so nothing of it is cut"),
    ("sheet.read.end.subprogram", "a subprogram after the end of the program that nothing calls: it is not run"),
    ("sheet.read.end.after_semicolon", "words after a `;` were not read, and no manual page at hand says that a `;` starts a comment on this control. Give each block its own line, and put a comment in round brackets"),
    ("sheet.read.end.stop_torch_on", "the program stops with the torch on: no code turns it off, and the head stands in one place"),
    ("sheet.read.end.change_torch_on", "a tool change with the torch on: the program can wait for Cycle Start there, and no code turns the torch off"),
    ("sheet.read.end.adapter_torch_on", "M212 or M213 with the torch on: on a machine with no Hypertherm adapter the program pauses there like at an M1, and no code turns the torch off"),
];
