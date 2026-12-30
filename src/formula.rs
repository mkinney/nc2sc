//! The value of a number, a variable or a formula in brackets, with `+ - * /` (#10) and on FANUC and
//! Haas the functions of `functions.rs` (#205). Anything else (MOD, a comparison, a name) is an
//! error, and so is an order of the operators that no page of the control gives.
//! Provenance: the rules of `variables.rs`, with their pages; our own code.

use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::functions::{Function, atan_of_two, find};
use crate::variables::{Rules, Variables, check};

/// How near to a whole number the number of a variable must be: float rounding, no more.
const NEAR: f64 = 1e-9;

/// Reads the text of a line from left to right.
pub(crate) struct Reader<'a> {
    rest: &'a str,
    rules: &'a Rules,
    vars: &'a Variables,
    /// It reads a setting or a condition, where ROUND gives a whole number.
    statement: bool,
}

impl<'a> Reader<'a> {
    pub fn new(rest: &'a str, rules: &'a Rules, vars: &'a Variables) -> Self {
        Reader {
            rest,
            rules,
            vars,
            statement: false,
        }
    }

    /// The reader of a setting or a condition. In the word of a block ROUND goes to the step of the
    /// address instead (B-63944EN/02 p.447, 96-8210 p.332). `vars.rough` starts again.
    pub fn statement(rest: &'a str, rules: &'a Rules, vars: &'a Variables) -> Self {
        vars.rough.set(false);
        Reader {
            statement: true,
            ..Reader::new(rest, rules, vars)
        }
    }

    /// The text that is not read yet.
    pub fn rest(&self) -> &'a str {
        self.rest
    }

    /// The next character that is not a space.
    pub fn peek(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start();
        self.rest.chars().next()
    }

    /// Steps over `c`, when it is next.
    pub fn take(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.rest = &self.rest[c.len_utf8()..];
        }
        found
    }

    /// The letters that come next.
    pub fn letters(&mut self) -> &'a str {
        self.peek();
        let end = self.rest.find(|c: char| !c.is_ascii_alphabetic());
        let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        self.rest = rest;
        word
    }

    /// The text of a number: a sign, digits and at most one point.
    pub fn number(&mut self) -> Option<&'a str> {
        self.peek();
        let sign = usize::from(self.rest.starts_with(['-', '+']));
        let digits = &self.rest[sign..];
        let end = digits.find(|c: char| !c.is_ascii_digit() && c != '.');
        let (text, rest) = self.rest.split_at(sign + end.unwrap_or(digits.len()));
        let one = text.matches('.').count() < 2 && text.contains(|c: char| c.is_ascii_digit());
        one.then(|| {
            self.rest = rest;
            text
        })
    }

    /// The number after `#`.
    pub fn index(&mut self, depth: usize) -> Result<u32, String> {
        let r = self.rules;
        let n = match self.peek() {
            Some('0'..='9') => {
                let end = self.rest.find(|c: char| !c.is_ascii_digit());
                let (text, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
                self.rest = rest;
                text.parse()
                    .map_err(|_| t("formula.number_too_large").to_string())?
            }
            Some('[') if r.indirect => whole(self.value(depth)?)?,
            // Each `#` goes one level deeper too: a long line of them must not fill the stack.
            Some('#') if r.double => whole(self.value(depth + 1)?)?,
            Some('[' | '#') => {
                return Err(t("formula.number_not_written_out").into());
            }
            Some('<') => return Err(t("formula.parameter_with_name").into()),
            _ => return Err(t("formula.no_number_after_sign").into()),
        };
        check(r, n)?;
        Ok(n)
    }

    /// A function with its value in brackets, which count as a level (B-63944EN/02 p.449).
    fn function(&mut self, depth: usize) -> Result<f64, String> {
        let names = self.rules.functions;
        if names.is_empty() {
            return Err(self.stop());
        }
        let word = self.letters();
        let Some(f) = find(names, word).filter(|_| self.peek() == Some('[')) else {
            return Err(tr!("formula.no_function", name = quote(word)));
        };
        if f == Function::Round && !self.statement {
            return Err(t("formula.round_in_a_word").into());
        }
        let before = self.vars.rough.get();
        let v = self.value(depth)?;
        // On FANUC this is ATAN with two values (p.446, p.447); no page of Haas says what it is.
        if f == Function::Atan && self.take('/') {
            if !self.rules.angle_ranges || self.peek() != Some('[') {
                return Err(t("formula.atan_divided").into());
            }
            let angle = atan_of_two(v, self.value(depth)?)?;
            self.vars.rough.set(true);
            return finite(angle);
        }
        let result = finite(f.of(v, self.rules.angle_ranges)?)?;
        if f.whole() {
            self.vars.rough.set(before);
        } else if f != Function::Abs {
            self.vars.rough.set(true);
        }
        if f.on_step(v) {
            self.vars.on_step.set(true);
        }
        Ok(result)
    }

    /// A number, a variable, a function or brackets, inside `depth` brackets.
    pub fn value(&mut self, depth: usize) -> Result<f64, String> {
        let next = self.peek();
        if let Some(text) = self.number() {
            let v: f64 = text
                .parse()
                .map_err(|_| t("formula.malformed_number").to_string())?;
            return finite(v);
        }
        if next == Some('-') {
            self.take('-');
            if !self.rules.minus {
                return Err(t("formula.minus_before_variable").into());
            }
            if !matches!(self.peek(), Some('#' | '[')) {
                return Err(t("formula.minus_before_other").into());
            }
            return Ok(-self.value(depth)?);
        }
        if next.is_some_and(|c| c.is_ascii_alphabetic()) {
            return self.function(depth);
        }
        let deep = depth >= self.rules.depth && (next == Some('[') || self.rules.double);
        if deep {
            return Err(tr!("formula.levels_of_brackets", depth = self.rules.depth));
        }
        if self.take('#') {
            let n = self.index(depth)?;
            return self.vars.get(self.rules, n);
        }
        if self.take('[') {
            let v = self.chain(depth + 1, true)?;
            return if self.take(']') {
                Ok(v)
            } else {
                Err(self.stop())
            };
        }
        Err(self.stop())
    }

    /// Values with operators between them. Outside brackets a `/` is not read: on FANUC it may skip
    /// the rest of the block.
    pub fn chain(&mut self, depth: usize, brackets: bool) -> Result<f64, String> {
        let r = self.rules;
        let (mut sum, mut term) = (0.0, self.value(depth)?);
        let (mut adds, mut times) = (None, None);
        let (mut any_add, mut any_time) = (false, false);
        while let Some(op @ ('+' | '-' | '*' | '/')) = self.peek() {
            if !brackets && (!r.bare || op == '/') {
                return Err(tr!("formula.brackets_around", op = op));
            }
            self.take(op);
            let add = matches!(op, '+' | '-');
            (any_add, any_time) = (any_add || add, any_time || !add);
            if any_add && any_time && !r.precedence {
                return Err(t("formula.order_not_known").into());
            }
            let last = if add { &mut adds } else { &mut times };
            if matches!(last.replace(op), Some('-' | '/')) && !r.from_left {
                return Err(t("formula.from_left_not_known").into());
            }
            let v = self.value(depth)?;
            match op {
                '*' => term *= v,
                '/' if v == 0.0 => return Err(t("formula.division_by_zero").into()),
                '/' => term /= v,
                _ => {
                    sum += term;
                    term = if op == '-' { -v } else { v };
                    times = None;
                }
            }
        }
        finite(sum + term)
    }

    /// Why the text cannot be read on.
    pub fn stop(&mut self) -> String {
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => if self.rules.functions.is_empty() {
                t("formula.only_operators")
            } else {
                t("formula.not_an_operator")
            }
            .into(),
            Some('(') => t("formula.comment_inside").into(),
            Some(c) => tr!("formula.not_expected", sign = c),
            None => t("formula.line_ends_early").into(),
        }
    }
}

fn finite(v: f64) -> Result<f64, String> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(t("formula.value_too_large").into())
    }
}

fn whole(v: f64) -> Result<u32, String> {
    let n = v.round();
    if (v - n).abs() > NEAR || !(0.0..=f64::from(u32::MAX)).contains(&n) {
        return Err(t("formula.number_not_whole").into());
    }
    Ok(n as u32)
}

#[cfg(test)]
#[path = "formula_tests.rs"]
mod tests;
