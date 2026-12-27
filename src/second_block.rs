//! The text after a `;` in a line, where no page says that a `;` starts a comment (#204). The
//! tokenizer takes it as a comment on every control, so a second block in the line would be lost.
//! Provenance: read for this rule, in our own words. FANUC B-62684EN/02 (Power Mate H, 1996): the
//! end of a block is LF in a file, and `;` is how the manual writes it (p.62); a `;` in the program
//! text itself is ignored (p.358); only round brackets make a comment (p.59). Haas Mill Programming
//! Workbook 2015 (printed pages): a block is a line of text, and the screen shows a `;` at its end
//! (p.22); comments are in round brackets (p.23). The controls on which a `;` starts a comment:
//! LinuxCNC p.925, PathPilot KB 1100MX p.4, Centroid p.237, grblHAL p.1 (ncfacts claims).

use crate::catalog::tr;
use crate::comments::quote;
use crate::dialect::{Control, Dialect};
use crate::interp::Interp;
use crate::issue::Severity;
use crate::mach::plain_comments;

const RULE: &str = "second-block";

/// A page says what a `;` is there, or the control's own reader refuses it (Okuma).
pub(crate) fn semicolon_is_known(c: Control) -> bool {
    match c {
        Control::LinuxCnc | Control::Tormach | Control::Centroid | Control::GrblHal => true,
        Control::Okuma | Control::Sinumerik => true,
        Control::Fanuc | Control::Haas => false,
        Control::Mach3 | Control::Mach4 | Control::Mazak | Control::Grbl => false,
    }
}

/// What stands after the first `;` of a line that is not in round brackets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// No text but comments in round brackets.
    Nothing,
    /// Text in which no control finds a word with a number or a macro statement.
    Prose,
    /// Words with numbers, or a macro statement.
    Words,
}

/// The line up to its first `;` outside round brackets, and the text after it.
fn split(line: &str) -> Option<(&str, &str)> {
    let mut comment = false;
    for (i, c) in line.char_indices() {
        match c {
            '(' => comment = true,
            ')' => comment = false,
            ';' if !comment => return Some((&line[..i], &line[i + 1..])),
            _ => {}
        }
    }
    None
}

/// The text without its comments, blanks and `;`, in upper case. The words of a sentence stay apart
/// by one blank.
fn bare(text: &str) -> String {
    let mut out = String::new();
    let mut comment = false;
    for c in text.chars() {
        match c {
            '(' => comment = true,
            ')' => comment = false,
            _ if comment => {}
            c if c == ';' || c.is_whitespace() || c.is_control() => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c => out.push(c.to_ascii_uppercase()),
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// A letter on its own, or a word of a macro statement, with a value after it. Blanks between them
/// do not count: `X 5.` is X5.
fn has_word(text: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.find(char::is_alphabetic) {
        rest = &rest[at..];
        let end = rest.find(|c: char| !c.is_alphabetic());
        let (name, after) = rest.split_at(end.unwrap_or(rest.len()));
        let macro_word = matches!(name, "GOTO" | "IF" | "WHILE" | "DO" | "END" | "THEN");
        let value = after.trim_start().trim_start_matches(['+', '-', ' ', '.']);
        let has_value = value.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '#' | '['));
        if has_value && (macro_word || (name.len() == 1 && name.is_ascii())) {
            return true;
        }
        rest = after;
    }
    false
}

/// What stands after the first `;` of the line.
pub fn after_semicolon(line: &str) -> After {
    let Some((before, after)) = split(line) else {
        return After::Nothing;
    };
    let text = bare(after);
    let digit = |c: char| c.is_ascii_digit() || c == '.';
    // The number before the `;` goes on when the control ignores it.
    let goes_on = text.starts_with(digit) && bare(before).ends_with(digit);
    let variable = text.split('#').skip(1).any(|t| {
        let t = t.trim_start();
        t.starts_with(|c: char| c.is_ascii_digit() || c == '[')
    });
    // A program number (FANUC B-62684EN/02 p.61), or the end of the file.
    let number = text.strip_prefix(':').map(str::trim_start);
    let number = number.is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()));
    if text.is_empty() {
        After::Nothing
    } else if goes_on || variable || number || text.starts_with('%') || has_word(&text) {
        After::Words
    } else {
        After::Prose
    }
}

impl Interp<'_> {
    /// Reports the text after a `;` in each line of the program, also in one that is not run: below
    /// the end, or in a subprogram that nothing calls.
    pub(crate) fn second_blocks(&mut self, program: &str) {
        if semicolon_is_known(self.d.control) {
            return;
        }
        for (i, raw) in program.lines().enumerate() {
            if raw.contains(';') && !own_comment(self.d, raw) {
                self.second_block(i + 1, raw);
            }
        }
    }

    fn second_block(&mut self, line: usize, raw: &str) {
        let (control, name) = (self.d.control, self.d.name);
        let found = after_semicolon(raw);
        let part = split(raw).map_or("", |s| s.1).trim();
        let (severity, text) = match (control, found) {
            (_, After::Nothing) => return,
            (Control::Fanuc, After::Words) => (
                Severity::Error,
                tr!("second_block.fanuc", text = quote(part)),
            ),
            (Control::Haas, After::Words) => (
                Severity::Error,
                tr!("second_block.haas", text = quote(part)),
            ),
            (_, After::Words) => (
                Severity::Warning,
                tr!("second_block.not_known", text = quote(part), control = name),
            ),
            (Control::Fanuc | Control::Haas, After::Prose) => {
                let text = tr!("second_block.prose", control = name);
                return self.once(line, Severity::Warning, RULE, text);
            }
            (_, After::Prose) => return,
        };
        self.issue(line, severity, RULE, text);
    }
}

/// The first comment sign of the line is one of Mach3 (`//`, or `%` in front), not a `;`.
fn own_comment(d: &Dialect, raw: &str) -> bool {
    // `plain_comments` puts a `;` in the place of that sign, and changes no other line.
    plain_comments(d, raw) != raw
}

#[cfg(test)]
mod tests {
    use super::After::{Nothing, Prose, Words};
    use super::after_semicolon;

    #[test]
    fn the_text_after_a_semicolon() {
        for (line, want) in [
            ("G0 X1.", Nothing),
            ("G0 X1. (a ; X2.)", Nothing),
            ("G0 X1. ; (X2.) ; \r", Nothing),
            ("G0 X1. ; X 2.", Words),
            ("G0 X1. ; X-.5", Words),
            ("G0 X1. ; X - #1", Words),
            ("G0 X1. ; if [#1 gt 2] goto 5", Words),
            ("G0 X1. ; end1", Words),
            ("G0 X1.; 5", Words),
            ("; 5 mm", Prose),
            ("(a) ; 5 mm", Prose),
            ("; ab5 \u{e9}5", Prose),
            ("; do it if you can", Prose),
            ("; x", Prose),
            ("; no # b = c", Prose),
        ] {
            assert_eq!(after_semicolon(line), want, "{line}");
        }
    }
}
