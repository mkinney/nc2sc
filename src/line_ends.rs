//! The line ends of a program: LF, or CR LF as on Windows (#131). Provenance: our own code.

/// No line has a carriage return before its end. The readers end a line at LF only, so what comes
/// after such a carriage return would be a part of the same block, or of its comment and lost.
pub(crate) fn check(text: &str) -> Result<(), String> {
    let inside = |l: &str| l.trim_end_matches('\r').contains('\r');
    match text.lines().position(inside) {
        Some(i) => Err(format!(
            "line {} of the program has a carriage return before its end: where the block ends is not clear, save the program with LF or CR LF line ends",
            i + 1
        )),
        None => Ok(()),
    }
}
