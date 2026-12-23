//! Program text after the end of the main program (M2, M30), which is not run (#111), and after a
//! `%` on a control where no fact says that it ends the program (#115).
//! Provenance: the ncfacts claims on M2 and M30 (LinuxCNC Documentation (PDF) p.908, Mach3Mill
//! p.111, Haas 96-8210 p.265: subprograms stand below the end), in our own words; our own code.

use std::collections::BTreeSet;

use nc_lint::token::Block;

use crate::block_skip::{does_nothing, is_return, slashed};
use crate::calls::{Cursor, label, read, rules};
use crate::comments::quote;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::oword::{Keyword, oword};

/// What the run has passed, for the lines that come next.
#[derive(Debug, Default)]
pub(crate) struct Passed {
    /// Program text.
    started: bool,
    /// Then a `%`.
    closed: bool,
}

/// The text of a `%` line after its `%`, without comments; `None`: the line does not start with `%`.
fn beside_percent(text: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix('%')?;
    let mut comment = false;
    let mut out = String::new();
    for c in rest.chars() {
        match c {
            ';' if !comment => break,
            '(' => comment = true,
            ')' => comment = false,
            c if comment || c == '%' || c.is_whitespace() || c.is_control() => {}
            c => out.push(c),
        }
    }
    Some(out)
}

/// The line has more than comments and control characters (an old editor ends a file with one).
pub(crate) fn is_text(b: &Block) -> bool {
    let shown = |c: char| !c.is_control() && !c.is_whitespace();
    let other = !b.is_percent && !b.format_issues.is_empty() && b.text.contains(shown);
    b.is_macro || !b.words.is_empty() || other
}

/// The part of the text that a line is in.
enum Part {
    None,
    /// A subprogram that a call has run.
    Run,
    /// A part that no call has run: its first line, and its name.
    NotRun(usize, String),
}

impl Interp<'_> {
    /// Reports the text from `at` on, after the block that ended the main program. `called`: the
    /// first line of each subprogram that was run. A subprogram that no call runs is a warning: it
    /// may be there for another program. Any other text is an error, because the program may have
    /// ended too early, or the file has a second program.
    pub(crate) fn after_main_end(&mut self, text: &str, mut at: Cursor, called: &BTreeSet<usize>) {
        if self.full {
            return;
        }
        let (mut part, mut closed) = (Part::None, false);
        while let Some((b, next)) = read(text, at, self.d) {
            at = next;
            let mach3 = self.d.control == Control::Mach3; // `%` is a comment (p.116)
            if let Some(more) = beside_percent(&b.text).filter(|_| !mach3) {
                if let Part::NotRun(line, _) = part {
                    return self.dropped(line);
                }
                if !more.is_empty() {
                    return self.dropped(b.line);
                }
                (part, closed) = (Part::None, true);
                continue;
            }
            if !is_text(&b) || (matches!(part, Part::None) && does_nothing(&b)) {
                continue;
            }
            // Grbl has no subprograms, and after the `%` no call reads one.
            if closed || self.d.control == Control::Grbl {
                return self.dropped(b.line);
            }
            let run = called.contains(&b.line);
            if run || matches!(part, Part::None) || label(&b).is_some() {
                if let Part::NotRun(line, _) = part {
                    return self.dropped(line);
                }
                part = match self.part_name(&b) {
                    _ if run => Part::Run,
                    Some(name) => Part::NotRun(b.line, name),
                    // The `endsub` after an M99.
                    None if b.is_macro && is_return(&b, self.d) => continue,
                    None => return self.dropped(b.line),
                };
            }
            // A return with `/` may be skipped: the subprogram goes on to the next one (#116).
            if is_return(&b, self.d) && !slashed(&b) {
                if let Part::NotRun(line, name) = part {
                    let text = format!(
                        "{name} is after the end of the program, and no call runs it: it is not in the part"
                    );
                    self.issue(line, Severity::Warning, "after-end", text);
                }
                part = Part::None;
            } else if let Part::NotRun(line, _) = part
                && b.codes('M').any(|c| matches!(c.1, 20 | 300))
            {
                return self.dropped(line); // a program, not a subprogram
            }
        }
        if let Part::NotRun(line, _) = part {
            self.dropped(line);
        }
    }

    fn dropped(&mut self, line: usize) {
        let text = "program text after the end of the program (M2 or M30): not run";
        self.issue(line, Severity::Error, "after-end", text.into());
    }

    /// The name of the subprogram or program that the line starts: `O<n>`, `o<n> sub`, or on Haas a
    /// block with an N, which an M97 may name.
    fn part_name(&self, b: &Block) -> Option<String> {
        if let Some(n) = label(b) {
            return Some(format!("O{n}"));
        }
        if self.d.linuxcnc_family() && b.is_macro {
            let w = oword(&b.text).filter(|w| w.keyword == Keyword::Sub)?;
            return Some(format!("o{} sub", quote(&w.name)));
        }
        let first = b.words.first().filter(|w| w.letter == 'N')?;
        let haas = self.d.control == Control::Haas;
        haas.then(|| format!("the part from {}", quote(&first.raw)))
    }

    /// Text after a second `%` is run on Grbl, grblHAL, Mach4, Mazak and Okuma, because no fact
    /// says that the `%` ends the program there. It is run with a warning. On Mach3 a line that
    /// starts with `%` is a comment (p.116).
    pub(crate) fn text_after_percent(&mut self, seen: &mut Passed, b: &Block) {
        if rules(self.d.control).is_some() || self.d.control == Control::Mach3 {
            return;
        }
        if seen.closed && is_text(b) {
            let text = "program text after the closing %: it was run, but no fact says if this control runs it";
            self.once(b.line, Severity::Warning, "after-end", text.into());
        }
        seen.closed |= b.is_percent && seen.started;
        seen.started |= is_text(b);
    }
}

#[cfg(test)]
mod tests {
    use super::beside_percent;

    #[test]
    fn the_text_beside_a_percent() {
        assert_eq!(beside_percent("% (a) ; b"), Some(String::new()));
        assert_eq!(beside_percent(" %"), Some(String::new()));
        assert_eq!(beside_percent("% G1 X10."), Some("G1X10.".into()));
        assert_eq!(beside_percent("G1 X10. (50 %)"), None);
    }
}
