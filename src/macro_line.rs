//! A line with macro variables: an assignment (`#1=[#2+1]`), or a block whose words take the value
//! of a variable or a formula (`G1 X#1`) (#10). The block is run with the values written out. Any
//! other macro statement (IF, WHILE, GOTO) stays an error.
//! Provenance: the rules of `variables.rs`, with their pages; our own code.

use nc_lint::token::{Block, tokenize};

use crate::calls::Target;
use crate::comments::quote;
use crate::dialect::Control;
use crate::formula::Reader;
use crate::interp::Interp;
use crate::issue::{Severity, Units};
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
            return self.dropped(b);
        }
        let mut text = after_number(&b.text);
        if self.d.control == Control::LinuxCnc {
            text = after_comments(text);
        }
        let found = if text.starts_with('/') && text.trim_start_matches(['/', ' ']).starts_with('#')
        {
            self.vars.unset_all();
            Err("a line that starts with / may be skipped, so the value is not known".into())
        } else if text.starts_with('#') {
            self.assign(b.line, text, &r).map(|()| Solved::Set)
        } else {
            let written = self.written(b, &r).map(Solved::Block);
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

    /// A block with no macro statement in its words. The lexer drops a sign or a number with no
    /// letter before it, and all that follows up to the next letter: in `/2 #1=5` the assignment.
    fn dropped(&mut self, b: &Block) -> Solved {
        let code = |raw: &str| raw.split(';').next().is_some_and(|c| c.contains(SIGNS));
        if !b.format_issues.iter().any(|(_, raw)| code(raw)) {
            return Solved::No;
        }
        self.vars.unset_all();
        // With words in the block, the dropped text is a `word-format` error.
        if !b.words.is_empty() {
            return Solved::No;
        }
        let why = "it does not start with a word or #, so what it sets is not known";
        self.macro_fault = Some(why.into());
        self.report_macro(b);
        self.read_comments(b);
        Solved::Set
    }

    /// The error of a macro statement, with the reason when there is one.
    pub(crate) fn report_macro(&mut self, b: &Block) {
        let why = self.macro_fault.take();
        let why = why.map(|w| format!(": {w}")).unwrap_or_default();
        let text = format!(
            "macro statement not simulated, it may move the tool: `{}`{why}",
            quote(&b.text)
        );
        self.issue(b.line, Severity::Error, "macro", text);
    }

    /// `#n=value`. A variable that could not be set has no value afterwards, not its old one.
    fn assign(&mut self, line: usize, text: &str, r: &Rules) -> Result<(), String> {
        let mut t = Reader::new(text, r, &self.vars);
        t.take('#');
        let n = match t.index(0) {
            Ok(n) => n,
            Err(e) => {
                self.vars.unset_all();
                return Err(e);
            }
        };
        let value = if t.take('=') {
            t.chain(0, false).and_then(|v| match t.peek() {
                None | Some('(' | ';') if only_comments(t.rest()) => Ok(v),
                _ => Err(format!("after the value, {}", t.stop())),
            })
        } else {
            Err(t.stop())
        };
        match value {
            Ok(v) => {
                self.vars.set(n, v);
                if r.option.iter().any(|o| o.contains(&n)) {
                    self.once(
                        line,
                        Severity::Warning,
                        "macro-option",
                        r.option_text.into(),
                    );
                }
            }
            // It may set more than one variable.
            Err(_) if text.matches('=').count() > 1 => self.vars.unset_all(),
            Err(_) => self.vars.unset(n),
        }
        value.map(|_| ())
    }

    /// The block with the values written out, rounded as the control does.
    fn written(&mut self, b: &Block, r: &Rules) -> Result<Block, String> {
        let w = self.write_out(&b.text, r)?;
        let Some(mut out) = tokenize(&w.text).into_iter().next() else {
            return Err("nothing to run".into());
        };
        if out.is_macro || !out.format_issues.is_empty() {
            return Err("the line cannot be read".into());
        }
        let call = |c: i64| matches!(c, 970 | 980 | 990 | 1980);
        if out.codes('M').any(|c| call(c.1)) {
            return Err("a subprogram call or return with a variable in its block".into());
        }
        // The start of a program is looked for in the text, before the values are known.
        if out.has('O') {
            return Err("an O number with a variable in its block".into());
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
            return Err("K from a variable is read on an arc only".into());
        }
        let unit = self.block_unit(&out).or(self.st.units);
        let steps = match unit.or(self.o.default_units) {
            Some(Units::Inch) => 10_000.0,
            _ => 1_000.0,
        };
        // The R of a G68 is an angle, not a length.
        let turn = out.has_code(('G', 680));
        let mut rounded = false;
        for i in w.from_variables {
            let Some(w) = out.words.get_mut(i) else {
                continue;
            };
            let Some(v) = w.value.filter(|_| is_length(w.letter)) else {
                continue;
            };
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
            let text = "the value of a variable is rounded in a word, here to 0.001 mm or 0.0001 inch, and an angle to 0.001 degree: a control that is set to another smallest unit rounds it otherwise";
            self.once(b.line, Severity::Warning, "macro-rounding", text.into());
        }
        (out.line, out.text) = (b.line, b.text.clone());
        Ok(out)
    }

    /// The values of an `o100 call`. One that is not known is an error here, also when the subroutine
    /// does not use it; it is `None`, so a use of it is an error too.
    pub(crate) fn call_values(&mut self, b: &Block, values: &[String]) -> Vec<Option<f64>> {
        let Some(r) = rules(self.d.control) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for v in values {
            let value = Reader::new(v, &r, &self.vars).value(0);
            if let Err(why) = &value {
                let text = format!(
                    "a value of the call is not known, in `{}`: {why}",
                    quote(&b.text)
                );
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

/// The value as the word has it. G, M, N, O, P, L and the letters with no use here must be written
/// out: they decide what the block is, not where it goes.
fn word_value(letter: char, v: f64) -> Result<String, String> {
    match letter {
        'F' | 'S' => Ok(decimal(v)),
        l if is_length(l) => Ok(decimal(v)),
        'D' | 'H' | 'T' => {
            let n = v.round();
            if (v - n).abs() > 1e-9 || !(0.0..=f64::from(u32::MAX)).contains(&n) {
                return Err(format!("{letter} is not a whole number"));
            }
            Ok(format!("{n:.0}"))
        }
        _ => Err(format!("{letter} from a variable is not read yet")),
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

/// The text of a block after its N number.
fn after_number(text: &str) -> &str {
    let after = text.strip_prefix(['N', 'n']).map(str::trim_start);
    let digits = after.filter(|t| t.starts_with(|c: char| c.is_ascii_digit()));
    digits.map_or(text, |t| {
        t.trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start()
    })
}

/// The text after the comments in brackets that it starts with.
fn after_comments(mut text: &str) -> &str {
    text = text.trim_start();
    while text.starts_with('(') {
        text = text.find(')').map_or("", |i| text[i + 1..].trim_start());
    }
    text
}

/// Nothing but comments is left.
fn only_comments(text: &str) -> bool {
    let rest = after_comments(text);
    rest.is_empty() || rest.starts_with(';')
}

/// The line has a `=` outside its comments: it may set a variable.
fn sets(text: &str) -> bool {
    let mut comment = false;
    for c in text.chars() {
        match c {
            '(' => comment = true,
            ')' => comment = false,
            ';' if !comment => return false,
            '=' if !comment => return true,
            _ => {}
        }
    }
    false
}
