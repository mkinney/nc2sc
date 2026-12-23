//! What the main program passes and does not run: the definitions of subprograms, and the text
//! after the closing `%` (#9; LinuxCNC Documentation (PDF) p.908: the control ignores it).
//! Provenance: the control facts named in `calls.rs`, in our own words; our own code.

use nc_lint::token::Block;

use super::Runner;
use crate::after_end::is_text;
use crate::block_skip::slashed;
use crate::calls::{Target, label, read};
use crate::interp::Interp;
use crate::issue::Severity;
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
    /// The end of a definition that starts on line `first`. With the block delete switch on, a `/`
    /// before its start or its end moves blocks into or out of the main program. When each line has
    /// a `/`, the control skips them all, and the warning is enough.
    fn skipped_end(&mut self, r: &Runner, first: usize, end: &Block, slash: &Slashes) {
        if slash.all {
            // Not again when a call runs it.
            self.said.insert(format!("block-skip-end:{}", end.line));
        } else if slash.first {
            let text = "a / before the start of a subprogram, but not before each of its blocks: with the block delete switch on, the control runs them in the main program, and gcode-sim did not check that";
            self.issue(first, Severity::Error, "block-skip", text.into());
        }
        self.note_skip(r.text, end, r.at);
    }

    /// Centroid takes a subprogram O9100 to O9999 out of the program into a file: the main
    /// program does not run it where it is (mill manual p.255, T-Series manual p.35).
    pub(super) fn skip_own_file(&mut self, r: &mut Runner, b: &Block, n: u64) -> bool {
        // A comment about a tool counts wherever it is, on the line of the number too (#54).
        self.read_comments(b);
        if b.has_code(('M', 990)) {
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
            if s.has_code(('M', 990)) {
                self.skipped_end(r, b.line, &s, &slash);
                return true;
            }
        }
        self.sub_error(b.line, format!("O{n} has no M99"));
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
                    let text = format!("a subroutine defined inside {target}: not allowed");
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
        self.sub_error(line, format!("{target} has no endsub"));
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
                let text = "program text after the closing %: not run";
                self.issue(s.line, Severity::Error, "after-end", text.into());
                break;
            }
        }
    }
}
