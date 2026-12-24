//! The English texts of `src/formula.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("formula.number_too_large", "the number of a variable is too large"),
    ("formula.number_not_written_out", "no page of this control gives a variable number that is not written out"),
    ("formula.parameter_with_name", "a parameter with a name is not read yet"),
    ("formula.no_number_after_sign", "no variable number after #"),
    ("formula.malformed_number", "a malformed number"),
    ("formula.minus_before_variable", "no page of this control gives a minus sign before a variable or a bracket: write [0-#1]"),
    ("formula.levels_of_brackets", "more than {depth} levels of brackets"),
    ("formula.brackets_around", "write brackets around a formula with {op}"),
    ("formula.order_not_known", "no page of this control says if * and / go before + and -: write brackets"),
    ("formula.from_left_not_known", "no page of this control says that equal operators go from the left: write brackets"),
    ("formula.division_by_zero", "a division by zero"),
    ("formula.only_operators", "only + - * / and brackets are read, no functions, comparisons or keywords"),
    ("formula.comment_inside", "a comment, or round brackets, inside a formula"),
    ("formula.not_expected", "`{sign}` is not expected there"),
    ("formula.line_ends_early", "the line ends too early"),
    ("formula.value_too_large", "a value that is too large"),
    ("formula.number_not_whole", "the number of a variable is not a whole number"),
];
