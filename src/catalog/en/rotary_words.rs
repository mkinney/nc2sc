//! The English texts of `src/rotary/words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rotary.words.setting_296", "Setting 296 can turn A at each tool change (96-8210 p.543); it is taken to be off"),
    ("rotary.words.with_tool_change", "A turns in the block of the tool change: no fact says which comes first. The tool is taken to be up"),
    ("rotary.words.not_read", "{raw}: {why}. After it the angle of A is not known"),
    ("rotary.words.feed", "a feed move, an arc or a cycle that turns A is not simulated yet: only G0 may turn it"),
    ("rotary.words.beside", "an A beside G{code} is not simulated"),
    ("rotary.words.call", "an A in the block of a call is not simulated"),
    ("rotary.words.compensation", "A turns while cutter compensation is on"),
    ("rotary.words.no_number", "it has no number that can be read"),
    ("rotary.words.no_point", "it has no decimal point, so the control may read it in 0.001 degree: write the decimal point"),
    ("rotary.words.from_unknown", "G91 turns A from an angle that is not known: give an angle in G90 first"),
    ("rotary.words.sign_is_direction", "on fanuc a minus can be the direction of the turn and not a part of the angle (parameter 1008 bit 1, B-64697EN/01 p.212): write the angle from 0 to 360, such as A270. for A-90."),
    ("rotary.words.bare_home", "G{code} with no axis moves every axis, A too: A turns to its machine zero, and its angle is not known after it"),
    ("rotary.words.home", "G{code} also turns A, to its machine position: its angle is not known after it"),
    ("rotary.words.offset_at_start", "the one at the start"),
];
