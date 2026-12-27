//! The English texts of `src/flow.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("flow.slash", "a jump, a condition or a loop in a line that starts with / depends on a switch of the control: it is not followed"),
    ("flow.comment_first", "a comment stands before the statement, and no page says that the control reads it there: put the comment after it"),
    ("flow.block_number", "after GOTO comes the number of a block in digits only, from 1 to {most}, and nothing else in the line: a number from a variable is not read yet"),
    ("flow.loop_number", "DO and END take the number 1, 2 or 3, and nothing else may be in the line"),
    ("flow.condition_in_brackets", "a condition is written in brackets, as in [#1 GT 2]"),
    ("flow.goto_or_then", "after the condition of an IF, only GOTO or THEN is read"),
    ("flow.then_setting", "after THEN, only the setting of a variable is read, as in THEN #1=2"),
    ("flow.no_do", "after the condition of a WHILE comes DO1, DO2 or DO3"),
    ("flow.one_comparison", "a condition is read as two values with EQ, NE, GT, GE, LT or LE between them, as in [#1 GT 2]: a formula in it needs its own brackets, as in [[#1+1] GT 2], and AND, OR and XOR are not read yet"),
    ("flow.too_near", "the two values of the condition differ by less than the rounding of a computer, so the control may decide it the other way: compare with a value between two steps, as in [#1 GT 0.05] for steps of 0.1"),
];
