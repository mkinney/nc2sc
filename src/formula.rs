//! The value of a number, a variable or a formula in brackets, with `+ - * /` (#10). Anything else
//! (a function, MOD, a comparison, a name) is an error, and so is an order of the operators that
//! no page of the control gives.
//! Provenance: the rules of `variables.rs`, with their pages; our own code.

use crate::variables::{Rules, Variables, check};

/// How near to a whole number the number of a variable must be: float rounding, no more.
const NEAR: f64 = 1e-9;

/// Reads the text of a line from left to right.
pub(crate) struct Reader<'a> {
    rest: &'a str,
    rules: &'a Rules,
    vars: &'a Variables,
}

impl<'a> Reader<'a> {
    pub fn new(rest: &'a str, rules: &'a Rules, vars: &'a Variables) -> Self {
        Reader { rest, rules, vars }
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
                    .map_err(|_| "the number of a variable is too large".to_string())?
            }
            Some('[') if r.indirect => whole(self.value(depth)?)?,
            // Each `#` goes one level deeper too: a long line of them must not fill the stack.
            Some('#') if r.double => whole(self.value(depth + 1)?)?,
            Some('[' | '#') => {
                return Err(
                    "no page of this control gives a variable number that is not written out"
                        .into(),
                );
            }
            Some('<') => return Err("a parameter with a name is not read yet".into()),
            _ => return Err("no variable number after #".into()),
        };
        check(r, n)?;
        Ok(n)
    }

    /// A number, a variable or brackets, inside `depth` brackets.
    pub fn value(&mut self, depth: usize) -> Result<f64, String> {
        let next = self.peek();
        if let Some(text) = self.number() {
            let v: f64 = text.parse().map_err(|_| "a malformed number".to_string())?;
            return finite(v);
        }
        if next == Some('-') {
            self.take('-');
            if !self.rules.minus || !matches!(self.peek(), Some('#' | '[')) {
                return Err("no page of this control gives a minus sign before a variable or a bracket: write [0-#1]".into());
            }
            return Ok(-self.value(depth)?);
        }
        let deep = depth >= self.rules.depth && (next == Some('[') || self.rules.double);
        if deep {
            return Err(format!("more than {} levels of brackets", self.rules.depth));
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
                return Err(format!("write brackets around a formula with {op}"));
            }
            self.take(op);
            let add = matches!(op, '+' | '-');
            (any_add, any_time) = (any_add || add, any_time || !add);
            if any_add && any_time && !r.precedence {
                return Err(
                    "no page of this control says if * and / go before + and -: write brackets"
                        .into(),
                );
            }
            let last = if add { &mut adds } else { &mut times };
            if matches!(last.replace(op), Some('-' | '/')) && !r.from_left {
                return Err("no page of this control says that equal operators go from the left: write brackets".into());
            }
            let v = self.value(depth)?;
            match op {
                '*' => term *= v,
                '/' if v == 0.0 => return Err("a division by zero".into()),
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
            Some(c) if c.is_ascii_alphabetic() => {
                "only + - * / and brackets are read, no functions, comparisons or keywords".into()
            }
            Some('(') => "a comment, or round brackets, inside a formula".into(),
            Some(c) => format!("`{c}` is not expected there"),
            None => "the line ends too early".into(),
        }
    }
}

fn finite(v: f64) -> Result<f64, String> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err("a value that is too large".into())
    }
}

fn whole(v: f64) -> Result<u32, String> {
    let n = v.round();
    if (v - n).abs() > NEAR || !(0.0..=f64::from(u32::MAX)).contains(&n) {
        return Err("the number of a variable is not a whole number".into());
    }
    Ok(n as u32)
}

#[cfg(test)]
#[path = "formula_tests.rs"]
mod tests;
