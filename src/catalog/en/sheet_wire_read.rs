//! The English texts of `sheet/src/wire/read.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.wire.read.signs.switched_off", "a block with / while G11 is on: the control leaves it out (G11 switches the block skip on), and the run here does not; take the block out, or put G12 before it"),
    ("sheet.wire.read.signs.after_semicolon", "words after a ; in the line: they are not read here, and no fact says what the control does with them; put a comment in round brackets, and each block on its own line"),
    ("sheet.wire.read.no_unit", "a length, and the program does not say its unit: taken as mm; give --units mm or --units inch, as the control is set"),
    ("sheet.wire.read.cut_without_wire", "a cut after the wire was cut (T90), with no T91 before it: there is no wire"),
    ("sheet.wire.read.threaded_by_hand", "no T91 before the first cut: the wire is taken as threaded by hand at the start of this move"),
    ("sheet.wire.read.no_condition", "no C word before this cut: the wire cuts with the condition that the control has from before"),
    ("sheet.wire.read.no_end", "the program has no M02: its end can be missing"),
    ("sheet.wire.read.kerf_not_known", "the kerf width of this pass is not known: give --kerf (one width, or C001=0.33 for each condition), or run the pass with G41 or G42 and give --offset"),
    ("sheet.wire.read.offset_while_on", "G41 or G42 while one is on: what the control does is not known; put G40 in a straight move first"),
    ("sheet.wire.read.offset_needs_h", "G41 or G42 needs an H word with the number of the offset register"),
    ("sheet.wire.read.negative_register", "a negative H number (the register taken with its sign turned) is not read yet: use the number of the register, and G41 or G42 for the side"),
    ("sheet.wire.read.register_not_known", "the value of {register} is in the control, or in the program's head in digits whose scale is a setting: give --offset {register}=<mm>"),
    ("sheet.wire.read.offset_off_needs_line", "G40 with the offset on: {rule}"),
];
