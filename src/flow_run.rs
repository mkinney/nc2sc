//! Runs GOTO, IF, WHILE, DO and END (#202). The values of the variables decide which line is next, as
//! on the control. When a statement cannot be followed, that is a `macro` error, and from there on
//! the lines are run in the order in which they stand: no jump is guessed.
//! Provenance: the pages named in `flow.rs` and `flow_index.rs`; our own code.

use nc_lint::token::Block;

use super::Runner;
use crate::calls::{Cursor, Target};
use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::flow::{Statement, holds};
use crate::flow_index::FlowIndex;
use crate::formula::Reader;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::limits::{MAX_MOVES, MAX_PROGRAM_BYTES};
use crate::macro_text::sets;
use crate::variables::rules;

/// Most jumps to a line above. A bound of the simulation: a loop with no end must not run for ever.
const MAX_BACK: usize = 1_000_000;

/// Most lines that run again, for each move that a program may have: 1000 blank lines in a loop are
/// few bytes, and take their time too. In all no more than [`MAX_MOVES`].
const LINES: usize = 8;

/// The jumps of a run.
#[derive(Default)]
pub(super) struct Flow {
    /// Built at the first statement.
    index: Option<Result<FlowIndex, String>>,
    /// Jumps to a line above.
    back: usize,
    /// A statement was not followed: no jump is run any more.
    off: bool,
}

impl Runner<'_> {
    /// Lines may run more than once now: in a subprogram, or after a jump to a line above.
    pub(super) fn repeats(&self) -> bool {
        !self.frames.is_empty() || self.looped()
    }

    /// The program has jumped to a line above.
    pub(super) fn looped(&self) -> bool {
        self.flow.back > 0
    }

    /// Counts a line that may run more than once; true when these are too many.
    pub(super) fn over(&mut self, bytes: usize, max_moves: usize) -> bool {
        self.spent.0 += bytes;
        self.spent.1 += 1;
        let lines = max_moves.saturating_mul(LINES).min(MAX_MOVES);
        self.spent.0 > MAX_PROGRAM_BYTES || self.spent.1 > lines
    }
}

impl Interp<'_> {
    /// The lines that run more than once are too many: the end of the run.
    pub(super) fn too_long(&mut self, r: &Runner, line: usize) {
        let max_program_bytes = MAX_PROGRAM_BYTES >> 20;
        let text = if r.spent.0 <= MAX_PROGRAM_BYTES {
            tr!("flow_run.too_many_lines", lines = r.spent.1 - 1)
        } else if r.looped() {
            tr!("flow_run.too_long", megabytes = max_program_bytes)
        } else {
            tr!(
                "subprogram.subprograms_written_out_often",
                max_program_bytes = max_program_bytes
            )
        };
        self.issue(line, Severity::Error, "too-large", text);
        self.out.unending = r.looped();
    }

    /// One statement; false ends the run.
    pub(super) fn flow(
        &mut self,
        r: &mut Runner,
        b: &Block,
        here: Cursor,
        found: Result<Statement, String>,
    ) -> bool {
        self.read_comments(b);
        let next = if r.flow.off && !matches!(found, Ok(Statement::IfThen(..))) {
            Err(t("flow_run.not_followed").into())
        } else {
            found.and_then(|s| self.next_line(r, b, s))
        };
        match next {
            Ok(None) => true,
            Ok(Some(to)) => self.jump(r, b.line, here, to),
            Err(why) => {
                r.flow.off = true;
                self.flow_error(b, why);
                true
            }
        }
    }

    fn flow_error(&mut self, b: &Block, why: String) {
        self.vars.unset_all();
        self.macro_fault = Some(why);
        self.report_macro(b);
    }

    /// The line that the statement goes to; `None`: the one below it.
    fn next_line(
        &mut self,
        r: &mut Runner,
        b: &Block,
        s: Statement,
    ) -> Result<Option<Cursor>, String> {
        if let Statement::IfThen(condition, setting) = s {
            self.if_then(b, condition, setting);
            return Ok(None);
        }
        let scope = r.scope();
        let index = r.flow.index.get_or_insert_with(|| {
            let index = FlowIndex::build(r.text, self.d);
            r.reached.targets = index.iter().flat_map(FlowIndex::targets).collect();
            index
        });
        let index = index.as_ref().map_err(String::clone)?;
        let around = |line| index.loop_at(line).ok_or(t("flow_run.not_in_index"));
        Ok(match s {
            Statement::Goto(n) => {
                let to = index.target(n, b.line, scope)?;
                self.one_way(b.line);
                Some(to)
            }
            Statement::IfGoto(condition, n) => {
                // The place is checked also when the jump is not taken.
                let to = index.target(n, b.line, scope)?;
                self.condition(b.line, condition)?.then_some(to)
            }
            Statement::Do(None, _) => None,
            Statement::Do(Some(condition), _) => {
                let after = around(b.line)?.after;
                (!self.condition(b.line, condition)?).then_some(after)
            }
            Statement::End(_) => {
                let l = around(b.line)?;
                // An M97 of Haas may start in the middle of a loop.
                if let Some(f) = r.frames.last()
                    && matches!(f.target, Target::Block(_))
                    && (l.start.line + 1..=l.end_line).contains(&f.start.line)
                {
                    return Err(t("flow_run.call_into_a_loop").into());
                }
                Some(l.start)
            }
            Statement::IfThen(..) => None,
        })
    }

    /// `IF [..] THEN #1=2`. When it is not known if the variable is set, no jump depends on it yet.
    fn if_then(&mut self, b: &Block, condition: &str, setting: Result<&str, String>) {
        let done = self.condition(b.line, condition).and_then(|yes| {
            // Haas passes over all that follows a false condition (96-8210 p.340). No page of FANUC
            // says that it passes over text that it cannot read.
            let passes = !yes && self.d.control == Control::Haas;
            let setting = if passes { "" } else { setting? };
            match rules(self.d.control).filter(|_| yes) {
                Some(r) => self.assign(b.line, setting, &r),
                None => Ok(()),
            }
        });
        if let Err(why) = done {
            // `assign` takes the value of its own variable away.
            if sets(&b.text) {
                self.vars.unset_all();
            }
            self.macro_fault = Some(why);
            self.report_macro(b);
        }
    }

    fn condition(&mut self, line: usize, text: &str) -> Result<bool, String> {
        let Some(r) = rules(self.d.control) else {
            return Err(t("flow_run.not_followed").into());
        };
        let found = holds(Reader::statement(text, &r, &self.vars));
        self.warn_on_step(line);
        let (yes, same) = found?;
        self.one_way(line);
        // The pages name this doubt for EQ (B-63944EN/02 p.450) and for a whole number (96-8210
        // p.301). A count or a length as written is not in doubt, the result of a function is.
        if same && self.vars.rough.get() && self.said.insert(format!("macro-at-limit:{line}")) {
            let text = t("flow_run.at_limit").into();
            self.issue(line, Severity::Warning, "macro-rounding", text);
        }
        Ok(yes)
    }

    /// The report says that the lines of the other ways were not checked.
    fn one_way(&mut self, line: usize) {
        self.note_once(line, "macro-path", t("flow_run.path").into());
    }

    /// Goes to the line; false ends the run.
    fn jump(&mut self, r: &mut Runner, line: usize, here: Cursor, to: Cursor) -> bool {
        self.comp_at_call(line, t("flow_run.jump"));
        r.at = to;
        if to.line > here.line {
            return true;
        }
        r.flow.back += 1;
        // A loop that makes no move ends by this count, and any other also by its moves.
        let most = self.max_moves.min(MAX_BACK);
        if r.flow.back > most {
            let text = tr!("flow_run.no_end", most = most);
            self.issue(line, Severity::Error, "too-large", text);
            self.out.unending = true;
            return false;
        }
        true
    }
}
