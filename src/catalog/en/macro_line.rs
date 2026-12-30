//! The English texts of `src/macro_line.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("macro_line.may_be_skipped", "a line that starts with / may be skipped, so the value is not known"),
    ("macro_line.beside_o_number", "a variable is set on the line of an O number, and gcode-sim runs it: no page read for {name} says that the control does; set it on a line of its own"),
    ("macro_line.comment_first", "a comment stands before a setting of a variable, and gcode-sim runs the setting: no page read for {name} says that the control does; put the comment after it"),
    ("macro_line.no_word_first", "it does not start with a word or #, so what it sets is not known"),
    ("macro_line.after_value", "after the value, {stop}"),
    ("macro_line.nothing_to_run", "nothing to run"),
    ("macro_line.not_readable", "the line cannot be read"),
    ("macro_line.call_in_block", "a subprogram call or return with a variable in its block"),
    ("macro_line.o_number_in_block", "an O number with a variable in its block"),
    ("macro_line.k_from_variable", "K from a variable is read on an arc only"),
    ("macro_line.polar_angle", "Y is the angle of polar coordinates (G16) here, its value has more than 3 decimals, and no page read for this control says how it is rounded: round it in the program"),
    ("macro_line.rounded", "the value of a variable is rounded in a word, here to 0.001 mm or 0.0001 inch, and an angle to 0.001 degree: a control that is set to another smallest unit rounds it otherwise"),
    ("macro_line.on_step", "FIX or FUP of a value that is exactly a whole number here: the rounding inside a control can make it a little less or more, and FIX then gives one less, or FUP one more. Write FIX[#1+0.001] or FUP[#1-0.001], so that it does not depend on that"),
    ("macro_line.call_value", "a value of the call is not known, in `{text}`: {why}"),
    ("macro_line.return_value", "the value that the subroutine gives back is not known, in `{text}`: {why}"),
    ("macro_line.feed_not_above_zero", "the feed F from a variable is zero or less"),
    ("macro_line.speed_below_zero", "the speed S from a variable is less than zero"),
    ("macro_line.not_whole", "{letter} is not a whole number"),
    ("macro_line.letter_not_read", "{letter} from a variable is not read yet"),
];
