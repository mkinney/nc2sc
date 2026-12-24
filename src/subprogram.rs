//! Runs a program line by line and follows its subprograms: M98 and M99, the Haas M97, and the
//! O-word `sub` and `call` of LinuxCNC and PathPilot (#9). A call that cannot be followed is an
//! error, `subprogram`. Modes stay as they are at a call and a return, as on the controls.
//! Provenance: the control facts named in `calls.rs`, in our own words; our own code.

use std::collections::BTreeSet;

use crate::catalog;
use crate::catalog::tr;
use nc_lint::token::Block;

use crate::after_end::Passed;
use crate::calls::{
    Call, Cursor, Index, Order, Rules, Target, call_of, centroid_own_file, label, read, rules,
};
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::labels;
use crate::limits::MAX_PROGRAM_BYTES;
use crate::macro_line::Solved;
use crate::modal_groups::has_exact_m;
use crate::oword::{Keyword, OWord, oword};

#[path = "subprogram_skip.rs"]
mod skip;

/// A subprogram that is open.
struct Frame {
    target: Target,
    start: Cursor,
    /// The line of the `O` number of the program that it is in, 0 when there is none.
    scope: usize,
    /// The line after the call.
    back: Cursor,
    /// Runs left, this one included.
    left: u64,
}

struct Runner<'t> {
    text: &'t str,
    at: Cursor,
    frames: Vec<Frame>,
    /// Built at the first call.
    index: Option<Result<Index, String>>,
    /// The program number of the main program.
    main: Option<u64>,
    /// The line of that number, 0 when there is none.
    main_line: usize,
    /// The main program has had a word.
    started: bool,
    /// Bytes of the lines run in subprograms, each time they run.
    spent: usize,
    /// The first move of the open call of the main program, and the line of that call.
    from: (usize, usize),
    /// The first line of each subprogram that was run.
    called: BTreeSet<usize>,
    passed: Passed,
}

impl Runner<'_> {
    /// The line of the `O` number of the program that runs now.
    fn scope(&self) -> usize {
        self.frames.last().map_or(self.main_line, |f| f.scope)
    }
}

impl Interp<'_> {
    /// Runs the program to its end, an M2 or M30, or an error that no block can be run after.
    pub(crate) fn run_program(&mut self, text: &str) {
        for (line, fault) in labels::faults(text, self.d) {
            self.sub_error(line, fault);
        }
        let mut r = Runner {
            text,
            at: Cursor::START,
            frames: Vec::new(),
            index: None,
            main: None,
            main_line: 0,
            started: false,
            spent: 0,
            from: (0, 0),
            called: BTreeSet::new(),
            passed: Passed::default(),
        };
        self.out.rapids = crate::dogleg::rapid_path(self.d.control);
        let (mut ended, mut last) = (false, 0);
        while !ended && let Some((b, next)) = read(text, r.at, self.d) {
            let here = std::mem::replace(&mut r.at, next);
            if !r.frames.is_empty() {
                r.spent += next.at - here.at;
                if r.spent > MAX_PROGRAM_BYTES {
                    let text = tr!(
                        "subprogram.subprograms_written_out_often",
                        max_program_bytes = MAX_PROGRAM_BYTES >> 20
                    );
                    self.issue(b.line, Severity::Error, "too-large", text);
                    break;
                }
            }
            self.out.clock.called_at = (!r.frames.is_empty()).then_some(r.from.1);
            ended = !self.step(&mut r, &b, here) || self.full;
            last = b.line;
        }
        if !ended && r.started && r.frames.is_empty() {
            self.no_program_end(last);
        }
        if let Some(f) = r.frames.last() {
            if !ended && r.spent <= MAX_PROGRAM_BYTES {
                let text = tr!("subprogram.program_ends_inside_no", target = f.target);
                self.issue(f.start.line, Severity::Error, "subprogram", text);
            }
            self.out
                .subs
                .push((r.from.0..self.out.moves.len(), r.from.1));
        }
    }

    fn sub_error(&mut self, line: usize, text: String) {
        self.issue(line, Severity::Error, "subprogram", text);
    }

    /// One line; false ends the run.
    fn step(&mut self, r: &mut Runner, b: &Block, here: Cursor) -> bool {
        self.note_skip(r.text, b, r.at);
        self.odd_text(b, r.text.get(r.at.at..).unwrap_or_default());
        self.text_after_percent(&mut r.passed, b);
        if self.d.linuxcnc_family()
            && b.is_macro
            && let Some(w) = oword(&b.text)
        {
            self.read_comments(b);
            return self.o_word(r, b, w, here);
        }
        let first = r.frames.last().is_some_and(|f| f.start == here);
        if let Some(f) = r.frames.last()
            && !first
            && (b.is_percent || label(b).is_some())
        {
            let text = tr!("subprogram.runs_next_program_no", target = f.target);
            self.sub_error(b.line, text);
            return false;
        }
        if r.frames.is_empty()
            && let Some(n) = label(b)
        {
            if self.d.control == Control::Centroid && centroid_own_file(n) {
                return self.skip_own_file(r, b, n);
            }
            if r.started && rules(self.d.control).is_some() {
                let text = tr!("subprogram.main_program_runs_into", n = n);
                self.sub_error(b.line, text);
                return false;
            }
            (r.main, r.main_line) = (Some(n), b.line);
        }
        // No fact says that a `%` ends the program on a control with no rules: it runs on there.
        if b.is_percent && r.started && rules(self.d.control).is_some() {
            self.after_end(r, b);
            return false;
        }
        r.started |= b.is_macro || !b.words.is_empty();
        let solved = match self.solve(b) {
            Solved::Set => return true,
            Solved::Block(with_values) => Some(with_values),
            Solved::No => None,
        };
        let b = solved.as_ref().unwrap_or(b);
        // An M2 or M30 ends the run, but not before the call and the return in its block are checked.
        let goes_on = self.block(b);
        if self.full {
            return false;
        }
        // `block` reports the calls of a control that has no rules.
        if rules(self.d.control).is_none() {
            if !goes_on {
                self.after_main_end(r.text, r.at, &r.called);
            }
            return goes_on;
        }
        match call_of(b, self.d) {
            Some(Ok(c)) => {
                if b.codes('G').next().is_some() {
                    let text = catalog::t("subprogram.codes_block_subprogram_call");
                    self.once(b.line, Severity::Warning, "call-with-modes", text.into());
                }
                self.call(r, b.line, c);
            }
            Some(Err(e)) => self.sub_error(b.line, tr!("subprogram.call_not_run", error = e)),
            None => {}
        }
        // M73 gives the modes back at the return (LinuxCNC p.986).
        if self.d.linuxcnc_family() && !r.frames.is_empty() && b.has_code(('M', 730)) {
            let text = catalog::t("subprogram.m73_subprogram_modes_come");
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        }
        if !goes_on && let Some(f) = r.frames.last() {
            let text = tr!("subprogram.m2_m30_inside_no", target = f.target);
            self.sub_error(b.line, text);
            return false;
        }
        if !goes_on {
            self.after_main_end(r.text, r.at, &r.called);
        }
        if b.is_macro || !has_exact_m(b, 990) {
            return goes_on;
        }
        if b.has('P') || b.has('L') || b.has('Q') {
            let text = catalog::t("subprogram.m99_word_jump_count");
            self.sub_error(b.line, text.into());
        }
        match r.frames.last() {
            Some(f) if matches!(f.target, Target::Sub(_)) => {
                let text = tr!("subprogram.m99_inside_two_styles", target = f.target);
                self.sub_error(b.line, text);
                false
            }
            Some(_) => {
                self.finish(r, b.line);
                true
            }
            None => {
                let text = catalog::t("subprogram.m99_main_program_control");
                self.sub_error(b.line, text.into());
                false
            }
        }
    }

    /// A line `o<name> sub`, `endsub`, `call` or `return`; false ends the run.
    fn o_word(&mut self, r: &mut Runner, b: &Block, w: OWord, here: Cursor) -> bool {
        r.started = true;
        if w.comment {
            let text = catalog::t("subprogram.comment_word_line_linuxcnc");
            self.once(b.line, Severity::Warning, "o-word-comment", text.into());
        }
        let target = Target::Sub(w.name);
        match (w.keyword, r.frames.last()) {
            (Keyword::Call, _) => {
                let values = self.call_values(b, &w.values, false);
                let open = r.frames.len();
                self.call(r, b.line, Call { target, repeats: 1 });
                if r.frames.len() > open {
                    self.vars.enter(values);
                }
                true
            }
            (Keyword::Sub, Some(f)) if f.start == here => true,
            (Keyword::Sub, Some(f)) => {
                let text = tr!(
                    "subprogram.inside_not_allowed",
                    target = target,
                    outer = f.target
                );
                self.sub_error(b.line, text);
                false
            }
            (Keyword::Sub, None) => self.skip_sub(r, b, &target),
            (_, Some(f)) if f.target == target => {
                // Read before the caller has its own variables again.
                self.call_values(b, &w.values, true);
                self.finish(r, b.line);
                true
            }
            _ => {
                let text = catalog::t("subprogram.endsub_return_no_subroutine");
                self.sub_error(b.line, text.into());
                false
            }
        }
    }

    /// Opens the subprogram, or says why it is not run.
    fn call(&mut self, r: &mut Runner, line: usize, c: Call) {
        let Some(rule) = rules(self.d.control) else {
            return;
        };
        if r.index.is_none() {
            r.index = Some(Index::build(r.text, self.d));
        }
        // A call that L0 skips must still be of the style that the program has.
        let found = self.index(r, &c.target).and_then(|index| {
            let place = || self.place(r, index, line, &c.target, &rule);
            (c.repeats > 0).then(place).transpose()
        });
        let start = match found {
            Ok(Some(start)) => start,
            Ok(None) => return,
            Err(e) => {
                self.sub_error(line, tr!("subprogram.call_not_run", error = e));
                return;
            }
        };
        self.comp_at_call(line, catalog::t("subprogram.subprogram_call"));
        if self.d.control == Control::Haas && matches!(c.target, Target::Program(_)) {
            let text = tr!("subprogram.m98_calls_program_own", target = c.target);
            self.once(line, Severity::Warning, "subprogram-file", text);
        }
        if r.frames.is_empty() {
            r.from = (self.out.moves.len(), line);
        }
        let scope = match c.target {
            Target::Program(_) => start.line,
            Target::Block(_) | Target::Sub(_) => r.scope(),
        };
        self.forget_locals(&c.target);
        r.called.insert(start.line);
        r.frames.push(Frame {
            target: c.target,
            start,
            scope,
            back: r.at,
            left: c.repeats,
        });
        r.at = start;
    }

    /// The subprograms of the program, when a call of `t` may be in it.
    fn index<'r>(&self, r: &'r Runner, t: &Target) -> Result<&'r Index, String> {
        let index = match &r.index {
            Some(Ok(index)) => index,
            Some(Err(e)) => return Err(e.clone()),
            None => return Err(catalog::t("subprogram.program_not_read_subprograms").into()),
        };
        if self.d.linuxcnc_family() && !matches!(t, Target::Sub(_)) && index.subs {
            return Err(catalog::t("subprogram.m98_program_word_subroutines").into());
        }
        Ok(index)
    }

    /// Where the target starts, when the control can call it from `line`.
    fn place(
        &self,
        r: &Runner,
        index: &Index,
        line: usize,
        t: &Target,
        rule: &Rules,
    ) -> Result<Cursor, String> {
        let sub = matches!(t, Target::Sub(_));
        let Some((start, count)) = index.place(t, r.scope()) else {
            return Err(tr!("subprogram.not_program_file_own", target = t));
        };
        if count > 1 {
            return Err(tr!("subprogram.lines_start", count = count, target = t));
        }
        // By the place: two programs may have a block of the same number.
        if r.frames.iter().any(|f| f.start == start)
            || r.main.map(Target::Program).as_ref() == Some(t)
        {
            return Err(tr!("subprogram.calls_itself_would_not", target = t));
        }
        // The line that the main program is at: the call, or the call that opened this subprogram.
        let main = r.frames.first().map_or(line, |f| f.back.line - 1);
        match if sub { Order::Passed } else { rule.order } {
            Order::Below if start.line <= line => {
                return Err(tr!("subprogram.not_below_call_control", target = t));
            }
            Order::Passed if start.line >= main => {
                return Err(tr!("subprogram.not_before_call_control", target = t));
            }
            _ => {}
        }
        if r.frames.len() >= rule.depth {
            return Err(tr!(
                "subprogram.more_subprograms_open_time",
                depth = rule.depth
            ));
        }
        Ok(start)
    }

    /// The end of a run of the open subprogram: again, or back to the line after the call.
    fn finish(&mut self, r: &mut Runner, line: usize) {
        self.comp_at_call(line, catalog::t("subprogram.return_subprogram"));
        let Some(f) = r.frames.last_mut() else {
            return;
        };
        f.left -= 1;
        if f.left > 0 {
            r.at = f.start;
            self.forget_locals(&f.target);
            return;
        }
        r.at = f.back;
        match r.frames.pop() {
            Some(f) if matches!(f.target, Target::Sub(_)) => self.vars.leave(),
            Some(f) => self.forget_locals(&f.target),
            None => {}
        }
        if r.frames.is_empty() {
            self.out
                .subs
                .push((r.from.0..self.out.moves.len(), r.from.1));
        }
    }
}
