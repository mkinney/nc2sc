//! The largest input files that are read (#39): a hostile or wrong file is refused with a clear
//! message before it fills the memory. Bounds of the simulation, not limits of a control.
//! Provenance: our own numbers.

use std::io::Read;
use std::path::Path;

use crate::catalog::{t, tr};
use crate::interp::Program;
use crate::issue::{Issue, Severity};

/// The largest program (64 MiB).
pub const MAX_PROGRAM_BYTES: usize = 64 << 20;
/// The longest line of a program (64 KiB), its comments included.
pub const MAX_LINE_BYTES: usize = 64 << 10;
/// The largest tool table (1 MiB).
pub const MAX_TABLE_BYTES: usize = 1 << 20;
/// The largest model file, STL or STEP (256 MiB).
pub const MAX_MODEL_BYTES: usize = 256 << 20;

/// `len` bytes of `what` are within `max`.
pub fn check_size(what: &str, len: usize, max: usize) -> Result<(), String> {
    if len <= max {
        return Ok(());
    }
    Err(tr!(
        "limits.larger_mib_most_read",
        what = what,
        mib = max >> 20
    ))
}

/// Each line of a program is within [`MAX_LINE_BYTES`], and has no carriage return inside
/// it (#131). That is checked first: a program with CR line ends only is one long line.
pub fn check_lines(text: &str) -> Result<(), String> {
    crate::line_ends::check(t("limits.program"), text)?;
    check_lengths(text)
}

fn check_lengths(text: &str) -> Result<(), String> {
    match text.lines().position(|l| l.len() > MAX_LINE_BYTES) {
        Some(i) => Err(tr!(
            "limits.line_program_longer_bytes",
            line = i + 1,
            max_line_bytes = MAX_LINE_BYTES
        )),
        None => Ok(()),
    }
}

/// Most moves of a program (#38). They bound the time of a run, and the memory of one that keeps its
/// moves (`--rebuild`, a bar, a library run with the list): about 100 bytes each.
pub const MAX_MOVES: usize = 4_000_000;

/// Most moves that a run of the command line keeps in memory (about 26 MB): a longer program is read
/// again for each walk over its moves, which takes more time (#19).
pub const KEPT_MOVES: usize = 250_000;

/// Most turns of a bar in a program: they are all kept until the sweep, about 500 bytes each (#211).
pub const MAX_TURNS: usize = 1_000_000;

/// A program is within [`MAX_PROGRAM_BYTES`], and each of its lines within [`MAX_LINE_BYTES`].
pub fn check_program(text: &str) -> Result<(), String> {
    check_size(t("limits.program"), text.len(), MAX_PROGRAM_BYTES)?;
    check_lines(text)
}

/// For a program over the limits, what the interpreter gives instead of reading it: one error,
/// `too-large` (or `line-ends`, #131), and no moves.
pub(crate) fn refuse_program(text: &str) -> Option<Program> {
    let what = t("limits.program");
    let (rule, text) = if let Err(e) = check_size(what, text.len(), MAX_PROGRAM_BYTES) {
        ("too-large", e)
    } else if let Err(e) = crate::line_ends::check(what, text) {
        ("line-ends", e)
    } else {
        ("too-large", check_lengths(text).err()?)
    };
    let mut out = Program::default();
    out.issues.push(Issue {
        line: 0,
        severity: Severity::Error,
        rule,
        text,
    });
    Some(out)
}

/// Reads a file of at most `max` bytes; of a larger one, no more than that is read.
pub fn read(path: &Path, what: &str, max: usize) -> Result<Vec<u8>, String> {
    let at = |e: String| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| at(e.to_string()))?;
    let mut bytes = Vec::new();
    // One byte over `max` tells a larger file; at `usize::MAX` the count stays at `u64::MAX`.
    let cap = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    file.take(cap)
        .read_to_end(&mut bytes)
        .map_err(|e| at(e.to_string()))?;
    check_size(what, bytes.len(), max).map_err(at)?;
    Ok(bytes)
}

/// [`read`] for a text file (UTF-8).
pub fn read_text(path: &Path, what: &str, max: usize) -> Result<String, String> {
    String::from_utf8(read(path, what, max)?)
        .map_err(|_| tr!("limits.not_utf_text", path = path.display(), what = what))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_at_the_limit_is_read_and_one_byte_more_is_not() {
        let at = "x".repeat(MAX_LINE_BYTES);
        assert_eq!(check_lines(&format!("G21\r\n{at}\r\nM30\n")), Ok(()));
        let e = check_lines(&format!("G21\n{at}x\nM30\n")).unwrap_err();
        assert!(e.contains("line 2 ") && e.contains("65536 bytes"), "{e}");
    }

    #[test]
    fn a_size_at_the_limit_is_read_and_one_byte_more_is_not() {
        assert_eq!(check_size("the file", 3 << 20, 3 << 20), Ok(()));
        let e = check_size("the file", (3 << 20) + 1, 3 << 20).unwrap_err();
        assert!(e.contains("the file is larger than 3 MiB"), "{e}");
    }

    #[test]
    fn read_with_no_limit_reads_the_whole_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let all = std::fs::read(&path).unwrap();
        assert!(!all.is_empty());
        assert_eq!(read(&path, "file", usize::MAX).unwrap(), all);
    }
}
