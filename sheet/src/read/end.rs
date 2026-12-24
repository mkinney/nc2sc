//! Program text below M2 or M30, and a program that stops with the torch on (#156).
//! Provenance: NIST RS274NGC v3 (NISTIR 6556, public) p.39 (the end of a program); ncfacts claims
//! (`data/ncfacts/tormach-pathpilot.jsonl`, qualifier `plasma`): Tormach UM10770 p.112 (the lines
//! below the end are skipped, and subprograms can stand there), p.143 (M0, M1) and p.145 (M6).

use gcode_sim::catalog::t;
use gcode_sim::issue::Severity;
use nc_lint::token::{Block, tokenize};

use super::Reader;
use crate::codes::{Act, Process};

impl Reader<'_> {
    /// The text below the line that ended the program: it is never run, so an outline there is not
    /// cut. The first line of it is an error. A laser has this from gcode-sim's reader (#111).
    pub(super) fn after_end(&mut self, text: &str, line: usize) {
        if self.is_laser() {
            return;
        }
        let mut in_sub = false;
        for (i, l) in text.lines().enumerate().skip(line) {
            for b in tokenize(l) {
                let word = b.text.trim_start().to_ascii_lowercase();
                let o_word = b.is_macro && word.starts_with('o') && self.is_plasma();
                if in_sub {
                    in_sub = !(o_word && word.contains("endsub"));
                } else if o_word && word.contains("sub") && !word.contains("endsub") {
                    in_sub = true;
                    let text = t("sheet.read.end.subprogram").into();
                    self.issue(i + 1, Severity::Warning, "after-end", text);
                } else if self.is_program(&b) {
                    return self.error(i + 1, "after-end", t("sheet.read.end.not_run"));
                }
            }
        }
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
    pub(super) fn torch_stop(&mut self, b: &Block) {
        if !self.lit || !self.is_plasma() {
            return;
        }
        let text = if b.has_code(('M', 0)) || b.has_code(('M', 10)) {
            t("sheet.read.end.stop_torch_on")
        } else if b.has_code(('M', 60)) {
            t("sheet.read.end.change_torch_on")
        } else {
            return;
        };
        self.issue(b.line, Severity::Warning, "stop-with-torch-on", text.into());
    }
}
