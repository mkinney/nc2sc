//! The line of a macro call, `G65 P9000 L2 X1.5 Z-#1` (#10): what it calls, how often, and which
//! local variable each letter sets. The call itself is run in `subprogram.rs`, as an M98 is.
//! Provenance: the ncfacts claims on G65 (Haas 96-8210 p.304-307, p.345; Centroid CNC12 mill manual
//! p.197, p.233, p.255) and those of CamCraftLabs `fanuc-macro-b` (B-63944EN/02 p.465-467), in our
//! own words; our own code.

use nc_lint::token::Block;

use crate::calls::{Call, Target, call_of, centroid_own_file};
use crate::catalog::{self, tr};
use crate::comments::quote;
use crate::dialect::{Control, Dialect};
use crate::formula::Reader;
use crate::interp::Interp;
use crate::issue::{Severity, Units};
use crate::macro_text::after_comments;
use crate::variables::{Argument as Given, Known, Rounding, rules};

/// The most digits of a program number or a repeat count that are read.
const MAX_DIGITS: usize = 9;

/// A letter of the call, the local variable that it sets, and its value as written.
#[derive(Debug, PartialEq)]
struct Argument {
    letter: char,
    variable: u32,
    value: String,
}

/// A G65 line.
#[derive(Debug, PartialEq)]
pub(crate) struct MacroCall {
    pub call: Call,
    arguments: Vec<Argument>,
}

/// The call of a G65 line; `None`: the line has no G65, or the control has no facts on it.
pub(crate) fn macro_call(b: &Block, d: &Dialect) -> Option<Result<MacroCall, String>> {
    let most = match d.control {
        Control::Fanuc => 999_999_999, // B-63944EN/02 p.465
        Control::Haas => 9_999,        // the four digits of the form on 96-8210 p.345
        Control::Centroid => u64::MAX,
        _ => return None,
    };
    // Most lines are moves: only one that may have the code is split into words.
    let coded = b.has_code(('G', 650));
    if !coded && !(b.is_macro && b.text.contains("65")) {
        return None;
    }
    let (words, readable) = words(&b.text);
    if !coded && !words.iter().any(is_g65) {
        return None;
    }
    Some(if readable {
        read(&words, d.control, most)
    } else {
        Err(catalog::t("macro_call.not_readable").into())
    })
}

/// What the block calls, by G65, M98 or M97.
pub(crate) fn called(b: &Block, d: &Dialect) -> Option<Target> {
    match macro_call(b, d) {
        Some(found) => found.ok().map(|c| c.call.target),
        None => call_of(b, d)?.ok().map(|c| c.target),
    }
}

type Written<'a> = (char, &'a str);

fn is_g65(w: &Written) -> bool {
    w.0 == 'G' && w.1.parse() == Ok(65.0)
}

/// The words of a line, each with its value as written, and whether the whole line was read.
fn words(text: &str) -> (Vec<Written<'_>>, bool) {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    rest = rest.strip_prefix('/').unwrap_or(rest);
    loop {
        rest = after_comments(rest);
        let Some(c) = rest.chars().next().filter(|c| *c != ';') else {
            return (out, true);
        };
        if !c.is_ascii_alphabetic() {
            return (out, false);
        }
        let (value, after) = rest[1..].split_at(value_end(&rest[1..]));
        if value.trim().is_empty() {
            return (out, false);
        }
        out.push((c.to_ascii_uppercase(), value.trim()));
        rest = after;
    }
}

/// Where the value of a word ends: at the next letter or comment outside its brackets.
fn value_end(text: &str) -> usize {
    let mut depth = 0_usize;
    let end = text.find(|c: char| {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ';' || c == '(' || (depth == 0 && c.is_ascii_alphabetic())
    });
    end.unwrap_or(text.len())
}

/// Digits only: a P or an L from a variable is not read.
fn count((letter, value): Written) -> Result<u64, String> {
    let digits = value.len() <= MAX_DIGITS && value.bytes().all(|c| c.is_ascii_digit());
    let n = value.parse().ok().filter(|_| digits);
    n.ok_or_else(|| tr!("macro_call.not_digits", letter = letter))
}

fn read(words: &[Written], control: Control, most: u64) -> Result<MacroCall, String> {
    let words = match words {
        // Its value ends at the next letter: `N10 #100=1.` would hide an assignment.
        [n @ ('N', _), rest @ ..] => {
            count(*n).map_err(|_| catalog::t("macro_call.block_number"))?;
            rest
        }
        all => all,
    };
    // FANUC p.466; a word before it on Haas and Centroid: no fact says what it does.
    let [first, words @ ..] = words else {
        return Err(catalog::t("macro_call.not_first").into());
    };
    if !is_g65(first) {
        return Err(catalog::t("macro_call.not_first").into());
    }
    let (mut p, mut l) = (None, None);
    let mut arguments: Vec<Argument> = Vec::new();
    for &(letter, value) in words {
        let slot = match letter {
            'P' => &mut p,
            'L' => &mut l,
            _ => {
                let variable = variable(letter, control)?;
                if arguments.iter().any(|a| a.letter == letter) {
                    return Err(tr!("macro_call.letter_twice", letter = letter));
                }
                // K before I may be a new set of I, J and K, which sets other variables.
                let set = |c: char| matches!(c, 'I'..='K');
                if set(letter) && arguments.iter().any(|a| set(a.letter) && a.letter > letter) {
                    return Err(catalog::t("macro_call.order_of_ijk").into());
                }
                arguments.push(Argument {
                    letter,
                    variable,
                    value: value.into(),
                });
                continue;
            }
        };
        if slot.replace(count((letter, value))?).is_some() {
            return Err(tr!("macro_call.letter_twice", letter = letter));
        }
    }
    let n = p.ok_or_else(|| catalog::t("macro_call.no_number").to_string())?;
    let allowed = match control {
        Control::Centroid => centroid_own_file(n),
        // The Pnnnnn of 96-8210 p.345. FANUC: longer numbers depend on the program format.
        Control::Haas => (1..=99_999).contains(&n),
        _ => (1..=9_999).contains(&n),
    };
    if !allowed {
        return Err(tr!("macro_call.number_not_read", n = n));
    }
    let repeats = l.unwrap_or(1);
    // L0 skips the call on Centroid (p.255); no fact covers it on the others.
    if repeats > most || (repeats == 0 && control != Control::Centroid) {
        return Err(tr!("macro_call.repeats", repeats = repeats));
    }
    let target = Target::Program(n);
    Ok(MacroCall {
        call: Call { target, repeats },
        arguments,
    })
}

/// The local variable that a letter sets (FANUC p.465, Haas p.304 and p.305, Centroid p.197).
fn variable(letter: char, control: Control) -> Result<u32, String> {
    // Haas sets #13 (p.305), and also runs an M code behind the G65 (p.345): which one, no fact says.
    if letter == 'M' && control == Control::Haas {
        return Err(catalog::t("macro_call.m_on_haas").into());
    }
    Ok(match letter {
        'A'..='C' => letter as u32 - 'A' as u32 + 1,
        'I'..='K' => letter as u32 - 'I' as u32 + 4,
        'D'..='F' => letter as u32 - 'D' as u32 + 7,
        'H' => 11,
        'M' => 13,
        'Q'..='Z' => letter as u32 - 'Q' as u32 + 17,
        _ => return Err(tr!("macro_call.no_argument", letter = letter)),
    })
}

impl Interp<'_> {
    /// The values of the letters, read with the variables of the caller. One that is not known is
    /// an error here, also when the macro does not use it, and `None`.
    pub(crate) fn argument_values(&mut self, b: &Block, c: &MacroCall) -> Vec<Given> {
        let mut out = Vec::new();
        for a in &c.arguments {
            self.vars.rough.set(false);
            let value = self.argument(a);
            let rough = self.vars.rough.take();
            self.warn_on_step(b.line);
            if let Err(why) = &value {
                let text = quote(&b.text);
                let text = tr!("macro_line.call_value", text = text, why = why);
                self.issue(b.line, Severity::Error, "macro", text);
            }
            let value = value.ok();
            if value.is_some_and(|v| self.finer_than_a_word(a, v)) {
                let text = catalog::t("macro_call.not_rounded");
                self.once(b.line, Severity::Warning, "macro-rounding", text.into());
            }
            out.push((a.variable, value.map(|v| Known { v, rough })));
        }
        out
    }

    fn argument(&self, a: &Argument) -> Result<f64, String> {
        let Some(r) = rules(self.d.control) else {
            return Err(catalog::t("macro_call.not_readable").into());
        };
        let mut t = Reader::new(&a.value, &r, &self.vars);
        let v = t.value(0)?;
        if t.peek().is_some() {
            return Err(t.stop());
        }
        // The step of a number with no point is of the letter and of settings (FANUC p.467, Haas
        // p.306). On Haas these letters take it as it is.
        let whole = self.d.control == Control::Haas && "DEFHST".contains(a.letter);
        let plain = !a.value.contains(['#', '[', '.']);
        if plain && v != 0.0 && self.d.whole_number_is_smallest_unit && !whole {
            return Err(tr!("macro_call.no_point", letter = a.letter));
        }
        Ok(v)
    }

    /// The control rounds a value in a word of a move, and no fact says if it does so in a G65.
    fn finer_than_a_word(&self, a: &Argument, v: f64) -> bool {
        let steps = match self.st.units.or(self.o.default_units) {
            Some(Units::Inch) => 10_000.0,
            _ => 1_000.0,
        };
        rules(self.d.control).is_some_and(|r| r.rounding != Rounding::No)
            && a.value.contains(['#', '['])
            && ((v * steps).round() / steps - v).abs() > 1e-9
    }
}

#[cfg(test)]
#[path = "macro_call_tests.rs"]
mod tests;
