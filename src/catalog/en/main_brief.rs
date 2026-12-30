//! The English texts of `src/main/brief.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("main_brief.angle", "  A{angle} ({cut}): max over-cut {over} mm, max under-cut {under} mm, max stock left uncut {left} mm: {result}"),
    ("main_brief.cut", "cut"),
    ("main_brief.not_cut", "not cut"),
    ("main_brief.turns_not_judged", "{verdict}, BUT the room at {count} of {turns} turns of A was not judged (a-turn-not-judged)"),
    ("main_brief.turns", "turns of A: {turns}, of which the room was judged at {judged}{room}"),
    ("main_brief.line_of", "{line} of {program}"),
    ("main_brief.least_room", ", the least {room} mm (line {line})"),
];
