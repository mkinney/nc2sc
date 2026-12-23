//! What the main program passes and does not run: the definitions of subprograms, and the text
//! after the closing `%` (#9; LinuxCNC Documentation (PDF) p.908: the control ignores it).
//! Provenance: the control facts named in `calls.rs`, in our own words; our own code.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use super::Runner;
use crate::block_codes::has_exact_m;
use crate::calls::{Target, label, read};
use crate::interp::Interp;
use crate::issue::Severity;
use crate::oword::{Keyword, oword};

impl Interp<'_> {
    /// Centroid takes a subprogram O9100 to O9999 out of the program into a file: the main
    /// program does not run it where it is (mill manual p.255, T-Series manual p.35).
    pub(super) fn skip_own_file(&mut self, r: &mut Runner, b: &Block, n: u64) -> bool {
        // A comment about a tool counts wherever it is, on the line of the number too (#54).
        self.read_comments(b);
        if has_exact_m(b, 990) {
            return true;
        }
        while let Some((s, next)) = read(r.text, r.at, self.d) {
            if s.is_percent || label(&s).is_some() {
                break;
            }
            r.at = next;
            self.read_comments(&s);
            if has_exact_m(&s, 990) {
                return true;
            }
        }
        self.sub_error(b.line, tr!("subprogram_skip.no_m99", n = n));
        false
    }

    /// The main program passes the definition of a subroutine and does not run it.
    pub(super) fn skip_sub(&mut self, r: &mut Runner, line: usize, target: &Target) -> bool {
        while let Some((b, next)) = read(r.text, r.at, self.d) {
            if b.is_percent {
                break;
            }
            r.at = next;
            self.read_comments(&b);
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
                Keyword::EndSub if Target::Sub(w.name) == *target => return true,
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
            if s.is_macro || !s.words.is_empty() {
                let text = t("subprogram_skip.program_text_after_closing");
                self.issue(s.line, Severity::Error, "after-end", text.into());
                break;
            }
        }
    }
}
