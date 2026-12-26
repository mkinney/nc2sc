//! Blocks that start with `/` (#116). gcode-sim runs them, as with the block delete switch off, and
//! says so. An end of the program or a return that the switch can skip is an error when it hides
//! other blocks: with the switch on, the control runs them, and they were not checked.
//! Provenance: the ncfacts claims on `/` (LinuxCNC Documentation (PDF) p.909, Haas 96-8210 p.302,
//! FANUC America D74F-0210-PB11/02.1 p.119, PathPilot Post Processor Guidelines p.8, grblHAL p.45,
//! Mach3Mill p.111), in our own words; our own code.

use nc_lint::token::Block;

use crate::after_end::is_text;
use crate::calls::{Cursor, read};
use crate::catalog::t;
use crate::dialect::{Control, Dialect};
use crate::interp::Interp;
use crate::issue::Severity;
use crate::macro_text::after_comments;
use crate::modal_groups::has_exact_m;
use crate::oword::{Keyword, oword};
use crate::variables::rules;

/// The block delete switches that a line, or a call that it is in, stands under (#195). A switch
/// skips all of its lines or none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Switches(u16);

impl Switches {
    pub const NONE: Switches = Switches(0);
    /// A `/` behind a comment, where no page says that it is the switch of a `/` in front.
    const BEHIND_COMMENT: u32 = 14;
    /// Any longer number. Like each `/2` here it is a `word-format` error, so nothing passes by it.
    const OTHER: u32 = 15;

    /// The switch of a line. `/2` is not `/`, and `/1` is not either: no fact says that they are one.
    fn of(b: &Block, d: &Dialect) -> Switches {
        let text = after_comments(&b.text);
        let Some(after) = text.strip_prefix('/') else {
            return Switches::NONE;
        };
        let digits = after.trim_start();
        let end = digits.find(|c: char| !c.is_ascii_digit());
        let bit = match &digits[..end.unwrap_or(digits.len())] {
            // All that follows a `/` is skipped: Haas Workbook 2015 p.28, PathPilot Post Processor
            // Guidelines p.8.
            "" if slashed(b) || matches!(d.control, Control::Haas | Control::Tormach) => 0,
            "" => Self::BEHIND_COMMENT,
            n => n.parse().ok().filter(|n| *n < 10).unwrap_or(Self::OTHER),
        };
        Switches(1 << bit)
    }

    pub fn and(self, other: Switches) -> Switches {
        Switches(self.0 | other.0)
    }

    pub fn all_in(self, others: Switches) -> bool {
        self.0 & !others.0 == 0
    }
}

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
    has_exact_m(b, 990)
}

impl Interp<'_> {
    /// The warning, once for each program, at its first such block.
    pub(crate) fn skip_warning(&mut self, line: usize) {
        let text = t("block_skip.taken_as_run");
        self.once(line, Severity::Warning, "block-skip", text.into());
    }

    /// Reports a block with `/`. `next` is the line after it.
    pub(crate) fn note_skip(&mut self, text: &str, b: &Block, next: Cursor) {
        let switch = Switches::of(b, self.d);
        self.vars.line_starts(switch);
        if !slashed(b) || !is_text(b) {
            // The variables depend on it, so it is not passed over (the review of #192).
            if switch != Switches::NONE && is_text(b) && rules(self.d.control).is_some() {
                self.skip_warning(b.line);
            }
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
            let text = t("block_skip.slash_before_end");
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
