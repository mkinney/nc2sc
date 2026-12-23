//! The line ends of a program and of a tool table: LF, with any carriage returns directly beside it,
//! as in CR LF on Windows (#131). Provenance: our own code.

/// No line of `what` has a carriage return between other characters. The readers end a line at LF
/// only, so what comes after such a carriage return would be a part of the same line, or of its
/// comment and lost. Beside the LF it is a blank at the start or the end of a line: nothing is lost.
pub(crate) fn check(what: &str, text: &str) -> Result<(), String> {
    let inside = |l: &str| l.trim_matches('\r').contains('\r');
    match text.lines().position(inside) {
        Some(i) => Err(format!(
            "line {} of {what} has a carriage return inside it: where the line ends is not clear, save the file with LF or CR LF line ends",
            i + 1
        )),
        None => Ok(()),
    }
}
