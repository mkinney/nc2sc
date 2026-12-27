//! Program text after the end of the main program (M2, M30), which is not run (#111), and after a
//! `%` on a control where no fact says that it ends the program (#115).
//! Provenance: the ncfacts claims on M2 and M30 (LinuxCNC Documentation (PDF) p.908, Mach3Mill
//! p.111, Haas 96-8210 p.265: subprograms stand below the end), in our own words; our own code.

use std::collections::BTreeSet;

use nc_lint::token::Block;

use crate::block_skip::{does_nothing, is_return, slashed};
use crate::calls::{Cursor, label, read, rules};
use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::dialect::{Control, Dialect};
use crate::interp::Interp;
use crate::issue::Severity;
use crate::oword::{Keyword, OWord, oword};

/// What the run has passed, for the lines that come next.
#[derive(Debug, Default)]
pub(crate) struct Passed {
    /// Program text.
    started: bool,
    /// Then a `%`.
    closed: bool,
}

/// The lines that a run has come to, and those that it could have come to.
#[derive(Debug, Default)]
pub(crate) struct Reached {
    /// The first line of each subprogram that was run.
    pub called: BTreeSet<usize>,
    /// The lines that a GOTO names.
    pub targets: BTreeSet<usize>,
    /// The first and the last line of each part that was run with no jump, call or return in it.
    spans: BTreeSet<(usize, usize)>,
    /// The part that is run now, and where its next line is.
    open: (usize, usize),
    next: usize,
}

impl Reached {
    /// The run comes to the line at `here`.
    pub fn pass(&mut self, here: Cursor, next: Cursor) {
        if here.at != self.next {
            self.spans.insert(self.open);
            self.open.0 = here.line;
        }
        (self.open.1, self.next) = (here.line, next.at);
    }

    /// The parts in the order of their lines, each line in one of them only.
    fn parts(&self) -> Vec<(usize, usize)> {
        let mut all: Vec<_> = self.spans.iter().copied().chain([self.open]).collect();
        all.sort_unstable();
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (from, to) in all {
            match out.last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => out.push((from, to)),
            }
        }
        out
    }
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
    /// A subprogram that a call has run, or lines that a jump goes to.
    Run,
    /// The same, after its return.
    RunDone,
    NotRun(Spare),
}

/// A subprogram that no call has run.
struct Spare {
    line: usize,
    name: String,
    /// The name of an `o<name> sub`, which goes on to its `endsub`.
    sub: Option<String>,
    /// The first line that no return has closed yet. A subprogram may have more than one return.
    open: Option<usize>,
}

/// The first line of a part that no call has run and no return has closed.
fn open_line(part: &Part) -> Option<usize> {
    match part {
        Part::NotRun(s) => s.open,
        _ => None,
    }
}

/// M2 or M30.
fn ends(b: &Block) -> bool {
    b.codes('M').any(|c| matches!(c.1, 20 | 300))
}

/// The block ends the subprogram: an M99, or for an `o<name> sub` its `endsub`. A `return` in it is
/// not its end.
fn closes(b: &Block, s: &Spare, d: &Dialect) -> bool {
    let end = |w: OWord| w.keyword == Keyword::EndSub && Some(&w.name) == s.sub.as_ref();
    is_return(b, d) && (!b.is_macro || oword(&b.text).is_some_and(end))
}

impl Interp<'_> {
    /// Reports the text from `at` on, after the block that ended the main program. A subprogram that
    /// no call runs is a warning: it may be there for another program. So is a part that a GOTO of
    /// the program names (#202). Any other text is an error, because the program may have ended too
    /// early, or the file has a second program.
    pub(crate) fn after_main_end(&mut self, text: &str, mut at: Cursor, reached: &Reached) {
        if self.full {
            return;
        }
        let parts = reached.parts();
        let ran = |line: usize| {
            let above = parts.partition_point(|p| p.0 <= line);
            above > 0 && parts[above - 1].1 >= line
        };
        let (mut part, mut closed) = (Part::None, false);
        // On Haas `N100 M9` may start a part: only the lines below it show that.
        let mut first: Option<(usize, String)> = None;
        while let Some((b, next)) = read(text, at, self.d) {
            at = next;
            let mach3 = self.d.control == Control::Mach3; // `%` is a comment (p.116)
            if let Some(more) = beside_percent(&b.text).filter(|_| !mach3) {
                if let Some(line) = open_line(&part) {
                    return self.dropped(line);
                }
                if !more.is_empty() {
                    return self.dropped(b.line);
                }
                (part, closed, first) = (Part::None, true, None);
                continue;
            }
            if !is_text(&b) {
                continue;
            }
            let named = matches!(part, Part::None | Part::RunDone)
                && reached.targets.contains(&b.line)
                && !ran(b.line);
            let run = reached.called.contains(&b.line) || ran(b.line) || named;
            let between = !matches!(part, Part::Run) && open_line(&part).is_none();
            if between && !run && does_nothing(&b) {
                if ends(&b) || is_return(&b, self.d) {
                    first = None;
                } else if first.is_none() {
                    first = self.part_name(&b).map(|name| (b.line, name));
                }
                continue;
            }
            // Grbl has no subprograms, and after the `%` no call reads one.
            if closed || self.d.control == Control::Grbl {
                return self.dropped(b.line);
            }
            if named {
                let text = t("after_end.not_reached");
                self.issue(b.line, Severity::Warning, "after-end", text.into());
            }
            if run || between || label(&b).is_some() {
                // On Haas a part with no return may run on into one that an M97 calls.
                let runs_on = run && self.d.control == Control::Haas && label(&b).is_none();
                match &part {
                    Part::NotRun(s) if runs_on && s.open.is_some() => self.spare(s),
                    _ => {
                        if let Some(line) = open_line(&part) {
                            return self.dropped(line);
                        }
                    }
                }
                let start = first.take().filter(|_| label(&b).is_none());
                let Some(next) = self.next_part(&b, run, start, part) else {
                    return self.dropped(b.line);
                };
                part = next;
            }
            match &mut part {
                // A return with `/` may be skipped: the subprogram goes on to the next one (#116).
                Part::NotRun(s) if !slashed(&b) && closes(&b, s, self.d) => {
                    s.open = None;
                    self.spare(s);
                }
                Part::Run if (is_return(&b, self.d) || ends(&b)) && !slashed(&b) => {
                    part = Part::RunDone;
                }
                // A program, not a subprogram.
                Part::NotRun(s) if ends(&b) => {
                    let line = s.open.unwrap_or(b.line);
                    return self.dropped(line);
                }
                _ => {}
            }
        }
        if let Some(line) = open_line(&part) {
            self.dropped(line);
        }
    }

    /// The part that the line is in, when the part above it (`old`) has ended; `None`: it is in no
    /// subprogram. `start`: a line above that may have started the part.
    fn next_part(
        &self,
        b: &Block,
        run: bool,
        start: Option<(usize, String)>,
        old: Part,
    ) -> Option<Part> {
        if run {
            return Some(Part::Run);
        }
        let word = b.is_macro.then(|| oword(&b.text)).flatten();
        let named = start.or_else(|| self.part_name(b).map(|name| (b.line, name)));
        if let Some((line, name)) = named {
            return Some(Part::NotRun(Spare {
                line,
                name,
                sub: word.map(|w| w.name),
                open: Some(line),
            }));
        }
        let endsub = word.is_some_and(|w| w.keyword == Keyword::EndSub);
        match old {
            // The `endsub` after an M99.
            Part::RunDone | Part::NotRun(_) if endsub => Some(old),
            // Below its return: a jump (GOTO) may come here.
            Part::NotRun(s) => Some(Part::NotRun(Spare {
                open: Some(b.line),
                ..s
            })),
            _ => None,
        }
    }

    /// The warning for a subprogram that no call runs, once for each.
    fn spare(&mut self, s: &Spare) {
        let text = tr!("after_end.no_call_runs", name = s.name);
        if self.said.insert(format!("after-end:{}", s.line)) {
            self.issue(s.line, Severity::Warning, "after-end", text);
        }
    }

    fn dropped(&mut self, line: usize) {
        let text = t("after_end.not_run");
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
        haas.then(|| tr!("after_end.part_from", raw = quote(&first.raw)))
    }

    /// Text after a second `%` is run on Grbl, grblHAL, Mach4, Mazak and Okuma, because no fact
    /// says that the `%` ends the program there. It is run with a warning. On Mach3 a line that
    /// starts with `%` is a comment (p.116).
    pub(crate) fn text_after_percent(&mut self, seen: &mut Passed, b: &Block) {
        if rules(self.d.control).is_some() || self.d.control == Control::Mach3 {
            return;
        }
        if seen.closed && is_text(b) {
            let text = t("after_end.after_percent");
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
