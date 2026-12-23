//! Blocks that start with `/` (#116). gcode-sim runs them, as with the block delete switch off, and
//! says so. An end of the program or a return that the switch can skip is an error when it hides
//! other blocks: with the switch on, the control runs them, and they were not checked.
//! Provenance: the ncfacts claims on `/` (LinuxCNC Documentation (PDF) p.909, Haas 96-8210 p.302,
//! FANUC America D74F-0210-PB11/02.1 p.119, PathPilot Post Processor Guidelines p.8, grblHAL p.45,
//! Mach3Mill p.111), in our own words; our own code.

use nc_lint::token::Block;

use crate::after_end::is_text;
use crate::calls::{Cursor, read};
use crate::dialect::{Control, Dialect};
use crate::interp::Interp;
use crate::issue::Severity;
use crate::oword::{Keyword, oword};

pub(crate) fn slashed(b: &Block) -> bool {
    b.text.trim_start().starts_with('/')
}

/// The block has one of these M codes, and no other word but an N.
fn only(b: &Block, codes: &[i64]) -> bool {
    let fits = |c: Option<(char, i64)>| matches!(c, Some(('M', m)) if codes.contains(&m));
    !b.is_macro
        && b.format_issues.is_empty()
        && b.codes('M').next().is_some()
        && b.words.iter().all(|w| w.letter == 'N' || fits(w.code()))
}

/// The block ends as the skipped block does, and does no more. A caller goes on after a return, so
/// there the spindle off is more, and an M2 or M30 is another end.
fn same_end(b: &Block, d: &Dialect, returns: bool) -> bool {
    if returns {
        return is_return(b, d) && (b.is_macro || only(b, &[990, 90]));
    }
    b.codes('M').any(|c| matches!(c.1, 20 | 300 | 990)) && does_nothing(b)
}

/// A block that ends, or that only turns the spindle or the coolant off.
pub(crate) fn does_nothing(b: &Block) -> bool {
    only(b, &[20, 300, 990, 50, 90])
}

/// M99, or an O-word `endsub` or `return`.
pub(crate) fn is_return(b: &Block, d: &Dialect) -> bool {
    if b.is_macro {
        let word = oword(&b.text).filter(|_| d.linuxcnc_family());
        return word.is_some_and(|w| matches!(w.keyword, Keyword::EndSub | Keyword::Return));
    }
    b.has_code(('M', 990))
}

impl Interp<'_> {
    /// The warning, once for each program, at its first such block.
    pub(crate) fn skip_warning(&mut self, line: usize) {
        let text =
            "a block with / is taken as run; the block delete switch of the control can skip it";
        self.once(line, Severity::Warning, "block-skip", text.into());
    }

    /// Reports a block with `/`. `next` is the line after it.
    pub(crate) fn note_skip(&mut self, text: &str, b: &Block, next: Cursor) {
        if !slashed(b) || !is_text(b) {
            return;
        }
        // The Okuma reader has the warning for the blocks that it runs.
        if self.d.control != Control::Okuma {
            self.skip_warning(b.line);
        }
        let returns = is_return(b, self.d);
        let ends = returns || b.codes('M').any(|c| matches!(c.1, 20 | 300));
        // Read ahead once for each line: a subprogram may run many times.
        if ends
            && self.said.insert(format!("block-skip-end:{}", b.line))
            && self.hides_blocks(text, next, returns)
        {
            let text = "a / before the end of the program or of a subprogram: with the block delete switch on, the control runs on into the blocks below, and gcode-sim did not check that";
            self.issue(b.line, Severity::Error, "block-skip", text.into());
        }
    }

    /// Without the end before `at`, the control comes to a block that does more than end. The other
    /// blocks with `/` are skipped too. The end of the file ends a program, but no subprogram.
    fn hides_blocks(&self, text: &str, mut at: Cursor, returns: bool) -> bool {
        // The coolant is not checked. The spindle off counts only when a caller goes on.
        let off: &[i64] = if returns { &[90] } else { &[50, 90] };
        while let Some((b, next)) = read(text, at, self.d) {
            at = next;
            if b.is_percent {
                break;
            }
            if slashed(&b) || !is_text(&b) || only(&b, off) {
                continue;
            }
            return !same_end(&b, self.d, returns);
        }
        returns
    }
}
