//! Runs a program line by line and follows its subprograms: M98 and M99, the Haas M97, and the
//! O-word `sub` and `call` of LinuxCNC and PathPilot (#9). A call that cannot be followed is an
//! error, `subprogram`. Modes stay as they are at a call and a return, as on the controls.
//! Provenance: the control facts named in `calls.rs`, in our own words; our own code.

use nc_lint::token::Block;

use crate::calls::{
    Call, Cursor, Index, Order, Rules, Target, call_of, centroid_own_file, label, read, rules,
};
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::labels;
use crate::limits::MAX_PROGRAM_BYTES;
use crate::oword::{Keyword, OWord, oword};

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
        };
        let mut ended = false;
        while !ended && let Some((b, next)) = read(text, r.at) {
            let here = std::mem::replace(&mut r.at, next);
            if !r.frames.is_empty() {
                r.spent += next.at - here.at;
                if r.spent > MAX_PROGRAM_BYTES {
                    let text = format!(
                        "the subprograms, written out as often as they run, are larger than {} MiB, the most that is read: not simulated from here on",
                        MAX_PROGRAM_BYTES >> 20
                    );
                    self.issue(b.line, Severity::Error, "too-large", text);
                    break;
                }
            }
            ended = !self.step(&mut r, &b, here) || self.full;
        }
        if let Some(f) = r.frames.last() {
            if !ended && r.spent <= MAX_PROGRAM_BYTES {
                let text = format!("the program ends inside {}: it has no return", f.target);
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
            let text = format!("{} runs on to the next program: it has no return", f.target);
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
                let text =
                    format!("the main program runs on into O{n}: there is no M30 or M2 before it");
                self.sub_error(b.line, text);
                return false;
            }
            (r.main, r.main_line) = (Some(n), b.line);
        }
        r.started |= b.is_macro || !b.words.is_empty();
        // An M2 or M30 ends the run, but not before the call and the return in its block are checked.
        let goes_on = self.block(b);
        if self.full {
            return false;
        }
        match call_of(b, self.d) {
            Some(Ok(c)) => {
                if b.codes('G').next().is_some() {
                    let text = "G codes in the block of a subprogram call are taken to hold in the subprogram: no fact confirms that yet";
                    self.once(b.line, Severity::Warning, "call-with-modes", text.into());
                }
                self.call(r, b.line, c);
            }
            Some(Err(e)) => self.sub_error(b.line, format!("the call is not run: {e}")),
            None => {}
        }
        // M73 gives the modes back at the return (LinuxCNC p.986).
        if self.d.linuxcnc_family() && !r.frames.is_empty() && b.has_code(('M', 730)) {
            let text = "M73 in a subprogram (the modes come back at its end) not simulated: later moves may be wrong";
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        }
        if !goes_on && let Some(f) = r.frames.last() {
            let text = format!(
                "M2 or M30 inside {}: it has no return, and what comes after the call is not run",
                f.target
            );
            self.sub_error(b.line, text);
            return false;
        }
        if b.is_macro || !b.has_code(('M', 990)) {
            return goes_on;
        }
        if b.has('P') || b.has('L') || b.has('Q') {
            let text = "M99 with a P, L or Q word (a jump or a count) not simulated: taken as a plain return";
            self.sub_error(b.line, text.into());
        }
        match r.frames.last() {
            Some(f) if matches!(f.target, Target::Sub(_)) => {
                let text = format!("M99 inside {}: the two styles do not mix", f.target);
                self.sub_error(b.line, text);
                false
            }
            Some(_) => {
                self.finish(r);
                true
            }
            None => {
                let text = "M99 in the main program: the control may run it again without end; it is simulated once";
                self.sub_error(b.line, text.into());
                false
            }
        }
    }

    /// Centroid takes a subprogram O9100 to O9999 out of the program into a file: the main
    /// program does not run it where it is (mill manual p.255, T-Series manual p.35).
    fn skip_own_file(&mut self, r: &mut Runner, b: &Block, n: u64) -> bool {
        // A comment about a tool counts wherever it is, on the line of the number too (#54).
        self.read_comments(b);
        if b.has_code(('M', 990)) {
            return true;
        }
        while let Some((s, next)) = read(r.text, r.at) {
            if s.is_percent || label(&s).is_some() {
                break;
            }
            r.at = next;
            self.read_comments(&s);
            if s.has_code(('M', 990)) {
                return true;
            }
        }
        self.sub_error(b.line, format!("O{n} has no M99"));
        false
    }

    /// A line `o<name> sub`, `endsub`, `call` or `return`; false ends the run.
    fn o_word(&mut self, r: &mut Runner, b: &Block, w: OWord, here: Cursor) -> bool {
        r.started = true;
        if w.comment {
            let text = "a comment on an O-word line: LinuxCNC does not define what it does (p.989)";
            self.once(b.line, Severity::Warning, "o-word-comment", text.into());
        }
        let target = Target::Sub(w.name);
        match (w.keyword, r.frames.last()) {
            (Keyword::Call, _) => {
                self.call(r, b.line, Call { target, repeats: 1 });
                true
            }
            (Keyword::Sub, Some(f)) if f.start == here => true,
            (Keyword::Sub, Some(f)) => {
                let text = format!("{target} inside {}: not allowed", f.target);
                self.sub_error(b.line, text);
                false
            }
            (Keyword::Sub, None) => self.skip_sub(r, b.line, &target),
            (_, Some(f)) if f.target == target => {
                self.finish(r);
                true
            }
            _ => {
                let text = "endsub or return with no subroutine of that name open";
                self.sub_error(b.line, text.into());
                false
            }
        }
    }

    /// The main program passes the definition of a subroutine and does not run it.
    fn skip_sub(&mut self, r: &mut Runner, line: usize, target: &Target) -> bool {
        while let Some((b, next)) = read(r.text, r.at) {
            r.at = next;
            self.read_comments(&b);
            let Some(w) = b.is_macro.then(|| oword(&b.text)).flatten() else {
                continue;
            };
            match w.keyword {
                Keyword::Sub => {
                    let text = format!("a subroutine defined inside {target}: not allowed");
                    self.sub_error(b.line, text);
                    return false;
                }
                Keyword::EndSub if Target::Sub(w.name) == *target => return true,
                _ => {}
            }
        }
        self.sub_error(line, format!("{target} has no endsub"));
        false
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
                self.sub_error(line, format!("the call is not run: {e}"));
                return;
            }
        };
        if self.d.control == Control::Haas && matches!(c.target, Target::Program(_)) {
            let text = format!(
                "M98 calls a program of its own on Haas (96-8210 p.261): the {} in this program was run, check that the control has the same one",
                c.target
            );
            self.once(line, Severity::Warning, "subprogram-file", text);
        }
        if r.frames.is_empty() {
            r.from = (self.out.moves.len(), line);
        }
        let scope = match c.target {
            Target::Program(_) => start.line,
            Target::Block(_) | Target::Sub(_) => r.scope(),
        };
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
            None => return Err("the program was not read for its subprograms".into()),
        };
        if self.d.linuxcnc_family() && !matches!(t, Target::Sub(_)) && index.subs {
            return Err(
                "M98 in a program with O-word subroutines: the two styles do not mix".into(),
            );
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
            return Err(format!(
                "{t} is not in this program (a file of its own is not read)"
            ));
        };
        if count > 1 {
            return Err(format!("{count} lines start {t}"));
        }
        // By the place: two programs may have a block of the same number.
        if r.frames.iter().any(|f| f.start == start)
            || r.main.map(Target::Program).as_ref() == Some(t)
        {
            return Err(format!("{t} calls itself, and that would not end"));
        }
        // The line that the main program is at: the call, or the call that opened this subprogram.
        let main = r.frames.first().map_or(line, |f| f.back.line - 1);
        match if sub { Order::Passed } else { rule.order } {
            Order::Below if start.line <= line => {
                return Err(format!("{t} is not below the call, as the control needs"));
            }
            Order::Passed if start.line >= main => {
                return Err(format!("{t} is not before the call, as the control needs"));
            }
            _ => {}
        }
        if r.frames.len() >= rule.depth {
            return Err(format!(
                "more than {} subprograms open at one time",
                rule.depth
            ));
        }
        Ok(start)
    }

    /// The end of a run of the open subprogram: again, or back to the line after the call.
    fn finish(&mut self, r: &mut Runner) {
        let Some(f) = r.frames.last_mut() else {
            return;
        };
        f.left -= 1;
        if f.left > 0 {
            r.at = f.start;
            return;
        }
        r.at = f.back;
        r.frames.pop();
        if r.frames.is_empty() {
            self.out
                .subs
                .push((r.from.0..self.out.moves.len(), r.from.1));
        }
    }
}
