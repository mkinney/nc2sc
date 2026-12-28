//! The English texts of `src/lost_words.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("lost_words.e_refused", "`{raw}`: {control} has no E word here and refuses the block. A number has no exponent: `X1E1` is X1 and E1"),
    ("lost_words.e_offset", "`{raw}`: an E selects a work offset on centroid (p.192), and gcode-sim does not follow it: write G54 to G59"),
    ("lost_words.nothing_takes", "`{raw}`: nothing in this block takes it, and no fact says what {control} does with it. gcode-sim ran the block without it"),
    ("lost_words.comment_refused", "a comment with no closing bracket: {control} refuses the line, and gcode-sim read all of it from the `(` on as a comment"),
    ("lost_words.comment_goes_on", "a comment with no closing bracket: on fanuc it goes on over the next lines up to a `)` (B-62684EN/02 p.59), and the control skips them, but gcode-sim reads them as blocks. Close it on its own line"),
    ("lost_words.comment_open","a comment with no closing bracket: gcode-sim read all of the line from the `(` on as a comment, and no fact says what the control does"),
    ("lost_words.end_mark", "an end-of-file mark (Ctrl-Z) with program text after it: gcode-sim ran that text, but some links to a control end the program here"),
    ("lost_words.no_end", "the program ends with no M2 or M30: the file may be cut off, and the spindle and the modes may stay on"),
];
