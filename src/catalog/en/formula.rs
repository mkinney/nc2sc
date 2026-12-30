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
    ("formula.minus_before_other", "a minus sign is read before a number, a variable or a bracket only: before a function write [0-SIN[#1]]"),
    ("formula.levels_of_brackets", "more than {depth} levels of brackets"),
    ("formula.brackets_around", "write brackets around a formula with {op}"),
    ("formula.order_not_known", "no page of this control says if * and / go before + and -: write brackets"),
    ("formula.from_left_not_known", "no page of this control says that equal operators go from the left: write brackets"),
    ("formula.division_by_zero", "a division by zero"),
    ("formula.only_operators", "only + - * / and brackets are read, no functions, comparisons or keywords"),
    ("formula.not_an_operator", "only + - * / are read between two values, and a function only in the brackets of a formula: no MOD, AND, OR, XOR, comparisons or keywords"),
    ("formula.no_function", "`{name}` is not read here: a function is SIN, COS, TAN, ASIN, ACOS, ATAN, SQRT, ABS, ROUND or FIX, on FANUC also FUP, LN and EXP, with its value in brackets, as in SIN[#1]"),
    ("formula.round_in_a_word", "ROUND in a word goes to the step of the address and not to a whole number, and that is not read yet: set a variable to the ROUND first, as in #1=ROUND[#2], or leave it out"),
    ("formula.atan_divided", "a / after ATAN[..]: on FANUC a second value in brackets must follow, as in ATAN[#1]/[#2], and for Haas no page says what it does. To divide the angle, write [ATAN[#1]]/2"),
    ("formula.comment_inside", "a comment, or round brackets, inside a formula"),
    ("formula.not_expected", "`{sign}` is not expected there"),
    ("formula.line_ends_early", "the line ends too early"),
    ("formula.value_too_large", "a value that is too large"),
    ("formula.number_not_whole", "the number of a variable is not a whole number"),
];
