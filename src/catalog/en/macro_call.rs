//! The English texts of `src/macro_call.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("macro_call.not_readable", "the G65 line cannot be read: after G65 come letters, each with a number, a variable or a formula in brackets"),
    ("macro_call.not_digits", "{letter} in a G65 line is read as a whole number in digits only, not from a variable"),
    ("macro_call.not_first", "G65 is not the first word of its line: what the words before it do is not known, write them on a line of their own"),
    ("macro_call.block_number", "N before a G65 is read as a block number in digits only: write other text on a line of its own"),
    ("macro_call.letter_twice", "{letter} is twice in the G65 line: only one set of values is read"),
    ("macro_call.order_of_ijk", "I, J and K are not in this order in the G65 line: the control may give them to other variables"),
    ("macro_call.no_number", "no P with the number of the macro in the G65 line"),
    ("macro_call.number_not_read", "P{n} is not a macro number that is read for this control"),
    ("macro_call.repeats", "a repeat count of {repeats} in a G65 line is not in the facts"),
    ("macro_call.m_on_haas", "M in a G65 line sets #13 or is run as an M code: the facts of Haas have both"),
    ("macro_call.no_argument", "{letter} cannot give a value to a macro"),
    ("macro_call.no_point", "{letter} has no decimal point, and what the macro gets then depends on the control and its settings: write the point"),
    ("macro_call.not_rounded", "a value in a G65 line has more decimals than a word of a move keeps: the macro gets it as it is, and no fact says if the control rounds it"),
    ("macro_call.own_program", "G65 calls a program of its own on Haas (96-8210 p.345): the {target} in this program was run, check that the control has the same one"),
];
