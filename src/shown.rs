//! Text from a program, a file name or a table as it is shown: a control character, and a character
//! that changes the order of the text around it, is written out (`\x1b`, `\u{202e}`), so what is on
//! the screen is what is in the file. And the two ways to print, which end quietly when nobody
//! reads any more (#176).
//! Provenance: our own code; the classes of the characters are Unicode's (Cc, and the format
//! characters of the bidirectional algorithm, UAX #9).

use std::io::{ErrorKind, Write};

/// A character that is not shown as itself: a control character (a line break too), a line or
/// paragraph separator, or one that only sets the direction of the text.
pub fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `text` on one line, with each character that [`hides`] written out; a tab is a space.
pub fn shown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !hides(c) {
            out.push(c);
        } else if c == '\t' {
            out.push(' ');
        } else if c.is_ascii() {
            out.push_str(&format!("\\x{:02x}", u32::from(c)));
        } else {
            out.extend(c.escape_unicode());
        }
    }
    out
}

/// Prints `text` as it is. A reader that has gone (`| head`) is no error: the files are written, and
/// the exit status still says the verdict.
pub fn print(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => Err(format!("stdout: {e}")),
        _ => Ok(()),
    }
}

/// A line on stderr; when that is closed, there is nowhere left to say so.
pub fn complain(text: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{text}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_characters_are_written_out_and_all_others_stay() {
        assert_eq!(shown("G1 X1. (é 漢 ± |`)"), "G1 X1. (é 漢 ± |`)");
        assert_eq!(shown("a\x1b[2J\r\n\tb\x7f"), "a\\x1b[2J\\x0d\\x0a b\\x7f");
        assert_eq!(shown("\u{9b}2J"), "\\u{9b}2J");
        let turns = "\u{61c}\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}";
        assert!(turns.chars().all(hides));
        assert_eq!(shown("x\u{202e}y"), "x\\u{202e}y");
        let once = shown("\0\x1b\u{2066}");
        assert_eq!(shown(&once), once);
    }
}
