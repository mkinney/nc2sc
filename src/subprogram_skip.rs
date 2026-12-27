//! What the main program passes and does not run: the definitions of subprograms, and the text
//! after the closing `%` (#9; LinuxCNC Documentation (PDF) p.908: the control ignores it).
//! Provenance: the control facts named in `calls.rs`, in our own words; our own code.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use super::{Frame, Runner};
use crate::after_end::is_text;
use crate::block_skip::slashed;
use crate::calls::{Index, Target, label, read};
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::macro_call::MacroCall;
use crate::modal_groups::has_exact_m;
use crate::oword::{Keyword, oword};

/// Which lines of a definition start with `/` (#116).
struct Slashes {
    first: bool,
    /// Each line of it that has more than a comment.
    all: bool,
}

impl Slashes {
    fn at(b: &Block) -> Slashes {
        let first = slashed(b);
        Slashes { first, all: first }
    }

    fn see(&mut self, b: &Block) {
        self.all &= slashed(b) || !is_text(b);
    }
}

impl Interp<'_> {
    /// What a call that is run changes before its subprogram: the variables, and the warning that an
    /// M98 of Haas calls a program of its own (#9).
    pub(super) fn before_call(&mut self, b: &Block, target: &Target) {
        if self.d.control == Control::Haas && matches!(target, Target::Program(_)) {
            let text = if has_exact_m(b, 980) {
                tr!("subprogram.m98_calls_program_own", target = target)
            } else {
                tr!("macro_call.own_program", target = target)
            };
            self.once(b.line, Severity::Warning, "subprogram-file", text);
        }
        self.forget_locals(target);
        if self.vars.line_may_be_skipped() {
            self.vars.skip_starts();
        }
    }

    /// The variables after a subprogram has run for the last time.
    pub(super) fn after_call(&mut self, f: &Frame) {
        if f.macro_call.is_some() || matches!(f.target, Target::Sub(_)) {
            self.vars.leave();
        } else {
            self.forget_locals(&f.target);
        }
        if f.skip {
            self.vars.skip_ends();
        }
    }

    /// The variables before a subprogram runs once more.
    pub(super) fn before_repeat(&mut self, f: &Frame) {
        match &f.macro_call {
            // They go on from the run before (96-8210 p.307).
            Some(_) if self.d.control == Control::Haas => {}
            Some(args) => self.vars.same_again(args),
            None => self.forget_locals(&f.target),
        }
    }

    /// Calls the macro of a G65 line (#10). Its words are values for the macro: they move nothing.
    pub(super) fn run_macro(
        &mut self,
        r: &mut Runner,
        b: &Block,
        found: Result<MacroCall, String>,
    ) {
        self.read_comments(b);
        let c = match found {
            Ok(c) => c,
            Err(e) => {
                self.sub_error(b.line, tr!("subprogram.call_not_run", error = e));
                return;
            }
        };
        // Read before the macro has variables of its own.
        let args = self.argument_values(b, &c);
        let open = r.frames.len();
        self.call(r, b, c.call);
        if let Some(f) = r.frames.get_mut(open) {
            self.vars.enter_macro(&args);
            f.macro_call = Some(args);
        }
    }

    /// The subprograms of the program, when a call of `t` may be in it.
    pub(super) fn index<'r>(&self, r: &'r Runner, target: &Target) -> Result<&'r Index, String> {
        let index = match &r.index {
            Some(Ok(index)) => index,
            Some(Err(e)) => return Err(e.clone()),
            None => return Err(t("subprogram.program_not_read_subprograms").into()),
        };
        if self.d.linuxcnc_family() && !matches!(target, Target::Sub(_)) && index.subs {
            return Err(t("subprogram.m98_program_word_subroutines").into());
        }
        Ok(index)
    }

    /// The end of a definition that starts on line `first`. With the block delete switch on, a `/`
    /// before its start or its end moves blocks into or out of the main program. When each line has
    /// a `/`, the control skips them all, and the warning is enough.
    fn skipped_end(&mut self, r: &Runner, first: usize, end: &Block, slash: &Slashes) {
        if slash.all {
            // Not again when a call runs it.
            self.said.insert(format!("block-skip-end:{}", end.line));
        } else if slash.first {
            let text = t("subprogram_skip.slash_before_start");
            self.issue(first, Severity::Error, "block-skip", text.into());
        }
        self.note_skip(r.text, end, r.at);
    }

    /// Centroid takes a subprogram O9100 to O9999 out of the program into a file: the main
    /// program does not run it where it is (mill manual p.255, T-Series manual p.35).
    pub(super) fn skip_own_file(&mut self, r: &mut Runner, b: &Block, n: u64) -> bool {
        // A comment about a tool counts wherever it is, on the line of the number too (#54).
        self.read_comments(b);
        if has_exact_m(b, 990) {
            return true;
        }
        let mut slash = Slashes::at(b);
        while let Some((s, next)) = read(r.text, r.at, self.d) {
            if s.is_percent || label(&s).is_some() {
                break;
            }
            r.at = next;
            self.read_comments(&s);
            slash.see(&s);
            if has_exact_m(&s, 990) {
                self.skipped_end(r, b.line, &s, &slash);
                return true;
            }
        }
        self.sub_error(b.line, tr!("subprogram_skip.no_m99", n = n));
        false
    }

    /// The main program passes the definition of a subroutine and does not run it.
    pub(super) fn skip_sub(&mut self, r: &mut Runner, first: &Block, target: &Target) -> bool {
        let line = first.line;
        let mut slash = Slashes::at(first);
        while let Some((b, next)) = read(r.text, r.at, self.d) {
            if b.is_percent {
                break;
            }
            r.at = next;
            self.read_comments(&b);
            slash.see(&b);
            let Some(w) = b.is_macro.then(|| oword(&b.text)).flatten() else {
                continue;
            };
            match w.keyword {
                Keyword::Sub => {
                    let text = tr!(
                        "subprogram_skip.subroutine_defined_inside_not",
                        target = target
                    );
                    self.sub_error(b.line, text);
                    return false;
                }
                Keyword::EndSub if Target::Sub(w.name) == *target => {
                    self.skipped_end(r, line, &b, &slash);
                    return true;
                }
                _ => {}
            }
        }
        self.sub_error(line, tr!("subprogram_skip.no_endsub", target = target));
        false
    }

    /// The closing `%`: program text after it is not run, and that is an error, because a stray `%`
    /// would else drop the moves below it in silence. Comments about tools count there too (#54).
    pub(super) fn after_end(&mut self, r: &mut Runner, b: &Block) {
        self.read_comments(b);
        while let Some((s, next)) = read(r.text, r.at, self.d) {
            r.at = next;
            self.read_comments(&s);
            // Also a line with no letter (`12.5`), but not one with only `%` signs (#204).
            let marks = s.text.chars().all(|c| c == '%' || c.is_whitespace());
            if is_text(&s) && !marks {
                let text = t("subprogram_skip.program_text_after_closing");
                self.issue(s.line, Severity::Error, "after-end", text.into());
                break;
            }
        }
    }
}
