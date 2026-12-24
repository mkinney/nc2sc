//! The English texts of `src/unused_words.rs`; the rules are in catalog/en.rs. Provenance: our own
//! wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("unused_words.nothing_uses", "nothing uses `{raw}` {place}: gcode-sim leaves it out, and the control may refuse it or do something else"),
    ("unused_words.beside", "beside G{code}"),
    ("unused_words.straight_beside_g4", "on a straight move beside G4"),
    ("unused_words.axes_beside_g50_1", "X, Y or Z beside G50.1 (mirror off): no fact says that it is a move on this control; not run"),
    ("unused_words.straight", "on a straight move"),
    ("unused_words.in_cycle", "in the cycle G{code}"),
    ("unused_words.zero_in_cycle", "{letter}0 in the cycle G{code}: the cycle does not use it, and the control may refuse it"),
    ("unused_words.arc_ignored", "{letter} on an arc in G{plane} is not used: the control ignores it"),
    ("unused_words.zero_on_arc", "{letter}0 on an arc in G{plane}: it is not a centre word of the plane, and the control may refuse it"),
    ("unused_words.on_arc", "on an arc in G{plane}"),
];
