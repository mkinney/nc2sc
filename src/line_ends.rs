//! The line ends of a program and of a tool table: LF, with any carriage returns directly beside it,
//! as in CR LF on Windows (#131). Provenance: our own code.

use crate::catalog::tr;

/// No line of `what` has a carriage return between other characters. The readers end a line at LF
/// only, so what comes after such a carriage return would be a part of the same line, or of its
/// comment and lost. Beside the LF it is a blank at the start or the end of a line: nothing is lost.
pub(crate) fn check(what: &str, text: &str) -> Result<(), String> {
    let inside = |l: &str| trim(l).contains('\r');
    match text.lines().position(inside) {
        Some(i) => Err(tr!(
            "line_ends.carriage_return_inside",
            line = i + 1,
            what = what
        )),
        None => Ok(()),
    }
}

/// A line without the carriage returns of its line end, for the tokenizer. That ends a line at each
/// carriage return: after LF CR its first block is empty, and the words would be lost (#140).
pub(crate) fn trim(line: &str) -> &str {
    line.trim_matches('\r')
}
