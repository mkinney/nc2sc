//! A line with macro variables: an assignment (`#1=[#2+1]`), or a block whose words take the value
//! of a variable or a formula (`G1 X#1`) (#10). The block is run with the values written out. IF,
//! WHILE and GOTO are in `flow.rs`; any other macro statement stays an error.
//! Provenance: the rules of `variables.rs`, with their pages; our own code.

use nc_lint::token::{Block, tokenize};

use crate::calls::Target;
use crate::catalog::{self, tr};
use crate::comments::quote;
use crate::dialect::Control;
use crate::formula::Reader;
use crate::interp::Interp;
use crate::issue::{Severity, Units};
use crate::macro_text::{after_comments, after_number, o_number, only_comments, sets};
use crate::transform::Kind;
use crate::variables::{Rounding, Rules, rules};

/// The signs that only a macro statement has.
const SIGNS: [char; 3] = ['#', '[', '='];

/// What a macro line is.
pub(crate) enum Solved {
    /// An assignment that is done, or a line that is reported already: nothing is left to run.
    Set,
    /// The block with the values in it.
    Block(Block),
    /// It cannot be run: the block itself is reported.
    No,
}

/// A line with the values written out, and which of its words took one.
struct Written {
    text: String,
    from_variables: Vec<usize>,
}

impl Interp<'_> {
    /// Runs an assignment, or writes the values into the block.
    pub(crate) fn solve(&mut self, b: &Block) -> Solved {
        let Some(r) = rules(self.d.control) else {
            return Solved::No;
        };
        if !b.is_macro {
            return self.dropped_macro(b);
        }
        // An O number of LinuxCNC and PathPilot has no other word on its line (LinuxCNC p.989).
        let numbered = o_number(&b.text).filter(|_| !self.d.linuxcnc_family());
        // One `/` in front of the line is read. Behind a comment or a number no page allows it.
        let line = b.text.trim_start();
        let after_slash = line.strip_prefix('/').map(str::trim_start);
        let start = numbered.map_or_else(|| after_number(after_slash.unwrap_or(line)), |o| o.1);
        let text = after_comments(start);
        let slash = (numbered.is_some() && after_slash.is_some()) || text.starts_with('/');
        let setting = after_comments(text.trim_start_matches(['/', ' '])).starts_with('#');
        let found = if slash && setting {
            self.vars.unset_all();
            Err(catalog::t("macro_line.may_be_skipped").into())
        } else if text.starts_with('#') {
            if numbered.is_some() {
                let text = tr!("macro_line.beside_o_number", name = self.d.name);
                self.setting_unsure(b.line, text);
            }
            if start.trim_start().starts_with('(') && !comment_first(self.d.control) {
                let text = tr!("macro_line.comment_first", name = self.d.name);
                self.setting_unsure(b.line, text);
            }
            self.assign(b.line, text, &r).map(|()| Solved::Set)
        } else {
            let written = self.written(b, &r).map(Solved::Block);
            self.warn_on_step(b.line);
            if written.is_err() && sets(&b.text) {
                self.vars.unset_all();
            }
            written
        };
        match found {
            Ok(solved) => {
                if matches!(solved, Solved::Set) {
                    self.read_comments(b);
                }
                solved
            }
            Err(why) => {
                self.macro_fault = Some(why);
                Solved::No
            }
        }
    }

    /// The setting is run, and no fact of the control says that it may stand there (#160).
    fn setting_unsure(&mut self, line: usize, text: String) {
        self.once(line, Severity::Warning, "macro-place", text);
    }

    /// A block with no macro statement in its words. The lexer drops a sign or a number with no
    /// letter before it, and all that follows up to the next letter: in `/2 #1=5` the assignment.
    fn dropped_macro(&mut self, b: &Block) -> Solved {
        let code = |raw: &str| raw.split(';').next().is_some_and(|c| c.contains(SIGNS));
        if !b.format_issues.iter().any(|(_, raw)| code(raw)) {
            return Solved::No;
        }
        self.vars.unset_all();
        // With words in the block, the dropped text is a `word-format` error.
        if !b.words.is_empty() {
            return Solved::No;
        }
        let why = catalog::t("macro_line.no_word_first");
        self.macro_fault = Some(why.into());
        self.report_macro(b);
        self.read_comments(b);
        Solved::Set
    }

    /// The error of a macro statement, with the reason when there is one.
    pub(crate) fn report_macro(&mut self, b: &Block) {
        let why = self.macro_fault.take();
        let why = why.map(|w| format!(": {w}")).unwrap_or_default();
        let text = tr!(
            "interp.macro_statement_not_simulated",
            text = quote(&b.text)
        );
        self.issue(b.line, Severity::Error, "macro", text + &why);
    }

    /// `#n=value`. A variable that could not be set has no value afterwards, not its old one.
    pub(crate) fn assign(&mut self, line: usize, text: &str, r: &Rules) -> Result<(), String> {
        let mut t = Reader::statement(text, r, &self.vars);
        t.take('#');
        let n = match t.index(0) {
            Ok(n) => n,
            Err(e) => {
                self.vars.unset_all();
                return Err(e);
            }
        };
        // Only what comes after the `=` counts for the value.
        self.vars.rough.set(false);
        let value = if t.take('=') {
            t.chain(0, false).and_then(|v| match t.peek() {
                None | Some('(' | ';') if only_comments(t.rest()) => Ok(v),
                _ => Err(tr!("macro_line.after_value", stop = t.stop())),
            })
        } else {
            Err(t.stop())
        };
        match value {
            Ok(v) => {
                self.vars.set(r, n, v);
                if r.option.iter().any(|o| o.contains(&r.slot(n))) {
                    self.once(
                        line,
                        Severity::Warning,
                        "macro-option",
                        catalog::t(r.option_text).into(),
                    );
                }
            }
            // It may set more than one variable.
            Err(_) if text.matches('=').count() > 1 => self.vars.unset_all(),
            Err(_) => self.vars.unset(r, n),
        }
        self.warn_on_step(line);
        value.map(|_| ())
    }

    /// A FIX or FUP was read of a whole number, which the control may have a little less or more. Each
    /// such line is named, since the remedy is for the line, and once when it runs many times (#229).
    pub(crate) fn warn_on_step(&mut self, line: usize) {
        if self.vars.on_step.take() && self.said.insert(format!("macro-on-step:{line}")) {
            let text = catalog::t("macro_line.on_step");
            self.issue(line, Severity::Warning, "macro-rounding", text.into());
        }
    }

    /// The block with the values written out, rounded as the control does.
    fn written(&mut self, b: &Block, r: &Rules) -> Result<Block, String> {
        if o_number(&b.text).is_some() {
            return Err(catalog::t("macro_line.o_number_in_block").into());
        }
        let w = self.write_out(&b.text, r)?;
        let Some(mut out) = tokenize(&w.text).into_iter().next() else {
            return Err(catalog::t("macro_line.nothing_to_run").into());
        };
        if out.is_macro || !out.format_issues.is_empty() {
            return Err(catalog::t("macro_line.not_readable").into());
        }
        let call = |c: i64| matches!(c, 970 | 980 | 990 | 1980);
        if out.codes('M').any(|c| call(c.1)) {
            return Err(catalog::t("macro_line.call_in_block").into());
        }
        // The start of a program is looked for in the text, before the values are known.
        if out.has('O') {
            return Err(catalog::t("macro_line.o_number_in_block").into());
        }
        // K is the number of holes in a FANUC cycle, and a length on an arc only.
        let arc = |g: i64| matches!(g, 20 | 30);
        let motions = |g: &i64| matches!(g, 0 | 10 | 20 | 30 | 730..=890);
        let motion = out.codes('G').map(|c| c.1).filter(motions).last();
        let motion = motion.or(self.st.motion);
        let letter = |i: &usize| out.words.get(*i).map(|w| w.letter);
        if self.d.control == Control::Fanuc
            && !motion.is_some_and(arc)
            && w.from_variables.iter().any(|i| letter(i) == Some('K'))
        {
            return Err(catalog::t("macro_line.k_from_variable").into());
        }
        let unit = self.block_unit(&out).or(self.st.units);
        let steps = match unit.or(self.o.default_units) {
            Some(Units::Inch) => 10_000.0,
            _ => 1_000.0,
        };
        // The R of a G68 is an angle, not a length.
        let turn = out.has_code(('G', 680));
        let polar = self.polar_after(&out);
        let mut rounded = false;
        for i in w.from_variables {
            let Some(w) = out.words.get_mut(i) else {
                continue;
            };
            let Some(v) = w.value.filter(|_| is_length(w.letter)) else {
                continue;
            };
            // No page gives the step of that angle: a value that a step of 0.001 changes is refused.
            let thousandths = (v * 1_000.0).round() / 1_000.0;
            if polar && w.letter == 'Y' && (thousandths - v).abs() > 1e-9 {
                return Err(catalog::t("macro_line.polar_angle").into());
            }
            if r.rounding != Rounding::No {
                let angle = matches!(w.letter, 'A'..='C') || (turn && w.letter == 'R');
                let steps = if angle { 1_000.0 } else { steps };
                let to = (v * steps).round() / steps;
                rounded |= (to - v).abs() > 1e-9;
                w.value = Some(to);
                w.raw = format!("{}{}", w.letter, decimal(to));
            }
        }
        if rounded && r.rounding == Rounding::BySetting {
            let text = catalog::t("macro_line.rounded");
            self.once(b.line, Severity::Warning, "macro-rounding", text.into());
        }
        (out.line, out.text) = (b.line, b.text.clone());
        Ok(out)
    }

    /// The Y of the block is the angle of polar coordinates (G16 of FANUC).
    fn polar_after(&self, b: &Block) -> bool {
        let on = matches!(self.st.transform.kind, Kind::Polar { .. });
        self.d.control == Control::Fanuc
            && (b.has_code(('G', 160)) || (on && !b.has_code(('G', 150))))
    }

    /// The values of an `o100 call`, or of its `endsub` or `return` (`back`). One that is not known
    /// is an error here, also when nothing uses it; it is `None`, so a use of it is an error too.
    pub(crate) fn call_values(
        &mut self,
        b: &Block,
        values: &[String],
        back: bool,
    ) -> Vec<Option<f64>> {
        let Some(r) = rules(self.d.control) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for v in values {
            let value = Reader::new(v, &r, &self.vars).value(0);
            if let Err(why) = &value {
                let line = quote(&b.text);
                let text = if back {
                    tr!("macro_line.return_value", text = line, why = why)
                } else {
                    tr!("macro_line.call_value", text = line, why = why)
                };
                self.issue(b.line, Severity::Error, "macro", text);
            }
            found.push(value.ok());
        }
        found
    }

    /// No page says what the local variables are in and after an M98 of PathPilot.
    pub(crate) fn forget_locals(&mut self, target: &Target) {
        if self.d.control == Control::Tormach && matches!(target, Target::Program(_)) {
            self.vars.take_locals();
        }
    }

    fn write_out(&self, text: &str, r: &Rules) -> Result<Written, String> {
        let mut t = Reader::new(text, r, &self.vars);
        let mut out = String::new();
        let (mut words, mut from_variables) = (0, Vec::new());
        while t.take('/') {}
        while let Some(c) = t.peek() {
            if c == ';' {
                out.push_str(t.rest());
                break;
            }
            if c == '(' {
                let rest = t.rest();
                let end = rest.find(')').map_or(rest.len(), |i| i + 1);
                out.push_str(&rest[..end]);
                t = Reader::new(&rest[end..], r, &self.vars);
                continue;
            }
            if !c.is_ascii_alphabetic() {
                return Err(t.stop());
            }
            t.take(c);
            let letter = c.to_ascii_uppercase();
            out.push(letter);
            if let Some(number) = t.number() {
                out.push_str(number);
            } else {
                if !matches!(t.peek(), Some('#' | '[' | '-')) {
                    return Err(t.stop());
                }
                out.push_str(&word_value(letter, t.value(0)?)?);
                from_variables.push(words);
            }
            out.push(' ');
            words += 1;
        }
        Ok(Written {
            text: out,
            from_variables,
        })
    }
}

/// A comment may stand before a setting: LinuxCNC 2.9.7 p.909 and p.921 (any order), PathPilot KB
/// 1100MX p.1 (words, settings and comments after the N number), Haas Workbook 2015 p.29 (text in
/// round brackets is ignored). No fact of FANUC or Centroid says it.
fn comment_first(control: Control) -> bool {
    !matches!(control, Control::Fanuc | Control::Centroid)
}

/// The value as the word has it. G, M, N, O, P, L and the letters with no use here must be written
/// out: they decide what the block is, not where it goes.
fn word_value(letter: char, v: f64) -> Result<String, String> {
    match letter {
        // The other checks do not see a wrong sign; S0 has its own (#107).
        'F' if v <= 0.0 => Err(catalog::t("macro_line.feed_not_above_zero").into()),
        'S' if v < 0.0 => Err(catalog::t("macro_line.speed_below_zero").into()),
        'F' | 'S' => Ok(decimal(v)),
        l if is_length(l) => Ok(decimal(v)),
        'D' | 'H' | 'T' => {
            let n = v.round();
            if (v - n).abs() > 1e-9 || !(0.0..=f64::from(u32::MAX)).contains(&n) {
                return Err(tr!("macro_line.not_whole", letter = letter));
            }
            Ok(format!("{n:.0}"))
        }
        _ => Err(tr!("macro_line.letter_not_read", letter = letter)),
    }
}

fn is_length(letter: char) -> bool {
    matches!(letter, 'A'..='C' | 'I'..='K' | 'Q' | 'R' | 'U'..='Z')
}

/// The number with a decimal point: the value of a variable is in whole units.
fn decimal(v: f64) -> String {
    let text = v.to_string();
    if text.contains('.') { text } else { text + "." }
}
