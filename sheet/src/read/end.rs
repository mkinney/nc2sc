//! Program text below M2 or M30, and a program that stops with the torch on (#156).
//! Provenance: NIST RS274NGC v3 (NISTIR 6556, public) p.39 (the end of a program); ncfacts claims
//! (`data/ncfacts/tormach-pathpilot.jsonl`, qualifier `plasma`): Tormach UM10770 p.112 (the lines
//! below the end are skipped, and subprograms can stand there), p.143 (M0, M1) and p.145 (M6).

use gcode_sim::catalog::t;
use gcode_sim::issue::Severity;
use gcode_sim::oword::{SubLine, sub_line};
use gcode_sim::second_block::{After, after_semicolon};
use nc_lint::token::{Block, tokenize};

use super::Reader;
use crate::codes::{Act, Process};

/// A subprogram below the end that is not closed yet.
struct Sub {
    line: usize,
    name: String,
    /// Its last program text is an M99.
    returned: bool,
}

impl Sub {
    fn new(line: usize, name: String) -> Self {
        Self {
            line,
            name,
            returned: false,
        }
    }
}

impl Reader<'_> {
    /// Words after a `;`, in each line of a laser or waterjet program: they are not read, and no page
    /// says that a `;` starts a comment there (#204). It does on PathPilot (KB 1100MX p.4).
    pub(super) fn after_semicolons(&mut self, text: &str) {
        if self.is_plasma() {
            return;
        }
        for (i, line) in text.lines().enumerate() {
            if after_semicolon(line) == After::Words {
                let said = t("sheet.read.end.after_semicolon").into();
                self.issue(i + 1, Severity::Warning, "second-block", said);
            }
        }
    }

    /// The text below the line that ended the program: it is never run, so an outline there is not
    /// cut. The first line of it is an error. A laser has this from gcode-sim's reader (#111).
    pub(super) fn after_end(&mut self, text: &str, line: usize) {
        if self.is_laser() {
            return;
        }
        let mut open: Option<Sub> = None;
        for (i, l) in text.lines().enumerate().skip(line) {
            for b in tokenize(l) {
                let word = sub_line(&b.text).filter(|_| self.is_plasma());
                match (&mut open, word) {
                    (Some(s), Some(SubLine::End(name))) if name == s.name => {
                        self.spare(s.line);
                        open = None;
                    }
                    (None, Some(SubLine::Start(name))) => open = Some(Sub::new(i + 1, name)),
                    // An M99 closed the one above.
                    (Some(s), Some(SubLine::Start(name))) if s.returned => {
                        self.spare(s.line);
                        open = Some(Sub::new(i + 1, name));
                    }
                    (Some(s), _) if b.has_code(('M', 990)) => {
                        // With `/` the control may skip it. A `/` in a comment does not count.
                        let code = b.text.split(['(', ';']).next().unwrap_or_default();
                        s.returned = !code.contains('/');
                    }
                    // Below its return a subprogram can go on, up to its `endsub` or the next M99.
                    (Some(s), _) => s.returned &= !self.is_program(&b),
                    (None, _) if self.is_program(&b) => return self.not_run(i + 1),
                    (None, _) => {}
                }
            }
        }
        match open {
            Some(s) if s.returned => self.spare(s.line),
            // With no end, the text below it can be a program.
            Some(s) => self.not_run(s.line),
            None => {}
        }
    }

    /// The warning for a subprogram that nothing calls.
    fn spare(&mut self, line: usize) {
        let text = t("sheet.read.end.subprogram").into();
        self.issue(line, Severity::Warning, "after-end", text);
    }

    fn not_run(&mut self, line: usize) {
        self.error(line, "after-end", t("sheet.read.end.not_run"));
    }

    /// The block has more than comments, a `%`, a second end, or codes that turn things off.
    fn is_program(&self, b: &Block) -> bool {
        let shown = |c: char| !c.is_control() && !c.is_whitespace();
        if b.is_percent {
            return false;
        }
        let ends = |c| {
            matches!(c, ('M', 20 | 300 | 990 | 50 | 90))
                || matches!(self.t.act(c), Some(Act::Off | Act::AbrasiveOff))
        };
        let other = b.words.iter().any(|w| !matches!(w.letter, 'M' | 'N'));
        b.is_macro
            || other
            || b.codes('M').any(|c| !ends(c))
            || !b.format_issues.is_empty() && b.text.contains(shown)
    }

    pub(super) fn is_plasma(&self) -> bool {
        self.t.process == Process::Plasma
    }

    /// M0, M1 or M6 with the torch on. No page says that the torch goes out there.
    /// M212 and M213 pause like an M1 when the machine has no Hypertherm adapter (Tormach UM10770
    /// p.148), and the program does not say if it has one.
    pub(super) fn torch_stop(&mut self, b: &Block) {
        if !self.lit || !self.is_plasma() {
            return;
        }
        let text = if b.has_code(('M', 0)) || b.has_code(('M', 10)) {
            t("sheet.read.end.stop_torch_on")
        } else if b.has_code(('M', 60)) {
            t("sheet.read.end.change_torch_on")
        } else if b.has_code(('M', 2120)) || b.has_code(('M', 2130)) {
            t("sheet.read.end.adapter_torch_on")
        } else {
            return;
        };
        self.issue(b.line, Severity::Warning, "stop-with-torch-on", text.into());
    }
}
