//! The macro statements that change which line is next, on FANUC and Haas (#202): `GOTO 10`,
//! `IF [#1 GT 2] GOTO 10`, `IF [#1 GT 2] THEN #1=2`, `WHILE [#1 LT 5] DO1` and `END1`. Here is one
//! line as written, and its condition; `flow_index.rs` has the places, `flow_run.rs` the run.
//! Provenance: the claims of CamCraftLabs `fanuc-macro-b` (B-63944EN/02 p.456-463) and the ncfacts
//! claims of Haas (96-8210 p.333-341), in our own words; our own code.

use nc_lint::token::Block;

use crate::block_skip::slashed;
use crate::catalog::{t, tr};
use crate::dialect::{Control, Dialect};
use crate::formula::Reader;
use crate::macro_text::{after_comments, after_number, is_setting, only_comments};

/// The largest block number of a GOTO (B-63944EN/02 p.456).
const MAX_BLOCK: u64 = 99_999_999;

/// How near two values that differ may be, for each unit of their size. Nearer ones come from the
/// rounding of a computer, and the control may round otherwise (B-63944EN/02 p.450).
const NEAR: f64 = 1e-9;

/// A statement, with the text of its condition without the outer brackets.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Statement<'a> {
    Goto(u64),
    IfGoto(&'a str, u64),
    /// What stands after THEN: a setting of a variable, or why it is not read.
    IfThen(&'a str, Result<&'a str, String>),
    /// `None`: a DO with no WHILE, which goes on until a jump leaves it (p.463, 96-8210 p.341).
    Do(Option<&'a str>, u32),
    End(u32),
}

/// The statement that the line starts with. `None`: it starts with none, or the control has no rules
/// for them here.
pub(crate) fn statement<'a>(b: &'a Block, d: &Dialect) -> Option<Result<Statement<'a>, String>> {
    let haas = d.control == Control::Haas;
    if !b.is_macro || !(haas || d.control == Control::Fanuc) {
        return None;
    }
    let line = b.text.trim_start();
    let line = line.strip_prefix('/').map_or(line, str::trim_start);
    let start = after_number(line);
    let (word, rest) = keyword(after_comments(start));
    let is = |k: &str| word.eq_ignore_ascii_case(k);
    let found = if is("GOTO") {
        block_number(rest).map(Statement::Goto)
    } else if is("IF") {
        read_if(rest)
    } else if is("WHILE") || (haas && is("WH")) {
        read_while(rest)
    } else if is("DO") {
        loop_number(rest).map(|n| Statement::Do(None, n))
    } else if is("END") {
        loop_number(rest).map(Statement::End)
    } else {
        return None;
    };
    Some(if slashed(b) {
        Err(t("flow.slash").into())
    } else if start.starts_with('(') {
        Err(t("flow.comment_first").into())
    } else {
        found
    })
}

/// The letters that the text starts with, and the text after them.
fn keyword(text: &str) -> (&str, &str) {
    let end = text.find(|c: char| !c.is_ascii_alphabetic());
    let (word, rest) = text.split_at(end.unwrap_or(text.len()));
    (word, rest.trim_start())
}

/// One of the keywords is in the text, outside its comments.
fn has_keyword(text: &str, keys: &[&str]) -> bool {
    let mut rest = after_comments(text);
    while let Some(c) = rest.chars().next().filter(|c| *c != ';') {
        let (word, after) = keyword(rest);
        if keys.iter().any(|k| word.eq_ignore_ascii_case(k)) {
            return true;
        }
        let after = if word.is_empty() {
            &rest[c.len_utf8()..]
        } else {
            after
        };
        rest = after_comments(after);
    }
    false
}

/// The line has a DO or an END that `statement` does not read: the loops of the program are in doubt.
pub(crate) fn hides_loop(b: &Block, d: &Dialect) -> bool {
    let read = matches!(
        statement(b, d),
        Some(Ok(Statement::Do(..) | Statement::End(_)))
    );
    !read && has_keyword(&b.text, &["DO", "END"])
}

/// Digits only, and nothing but a comment after them.
fn digits(text: &str) -> Option<u64> {
    let end = text.find(|c: char| !c.is_ascii_digit());
    let (n, rest) = text.split_at(end.unwrap_or(text.len()));
    n.parse().ok().filter(|_| only_comments(rest))
}

fn block_number(text: &str) -> Result<u64, String> {
    let n = digits(text).filter(|n| (1..=MAX_BLOCK).contains(n));
    n.ok_or_else(|| tr!("flow.block_number", most = MAX_BLOCK))
}

fn loop_number(text: &str) -> Result<u32, String> {
    let n = digits(text).filter(|n| (1..=3).contains(n));
    n.map(|n| n as u32)
        .ok_or_else(|| t("flow.loop_number").into())
}

/// The text in the brackets that the text starts with, and the text after them.
fn condition(text: &str) -> Result<(&str, &str), String> {
    let mut depth = 0_usize;
    for (i, c) in text.char_indices() {
        match c {
            '[' => depth += 1,
            ']' if depth == 1 => return Ok((&text[1..i], text[i + 1..].trim_start())),
            ']' if depth > 1 => depth -= 1,
            _ if depth == 0 => break,
            _ => {}
        }
    }
    Err(t("flow.condition_in_brackets").into())
}

fn read_if(text: &str) -> Result<Statement<'_>, String> {
    let (condition, rest) = condition(text)?;
    let (word, rest) = keyword(rest);
    if word.eq_ignore_ascii_case("GOTO") {
        return Ok(Statement::IfGoto(condition, block_number(rest)?));
    }
    if !word.eq_ignore_ascii_case("THEN") {
        return Err(t("flow.goto_or_then").into());
    }
    // A jump there is not allowed (96-8210 p.340), also when this run does not come to it.
    if has_keyword(rest, &["GOTO", "IF", "THEN", "WHILE", "WH", "DO", "END"]) {
        return Err(t("flow.then_setting").into());
    }
    let sets = is_setting(rest).then_some(rest);
    let sets = sets.ok_or_else(|| t("flow.then_setting").into());
    Ok(Statement::IfThen(condition, sets))
}

fn read_while(text: &str) -> Result<Statement<'_>, String> {
    let (condition, rest) = condition(text)?;
    let (word, rest) = keyword(rest);
    if !word.eq_ignore_ascii_case("DO") {
        return Err(t("flow.no_do").into());
    }
    Ok(Statement::Do(Some(condition), loop_number(rest)?))
}

/// Two values with one comparison between them. The pages do not say in which order a comparison and
/// `+ - * /` go, so each side is one value: a formula there needs its own brackets. The result is if
/// it holds, and if the two are the same: each comparison turns there.
pub(crate) fn holds(mut r: Reader) -> Result<(bool, bool), String> {
    let a = r.value(1)?;
    let word = r.letters();
    let compare: fn(f64, f64) -> bool = match word.to_ascii_uppercase().as_str() {
        "EQ" => |a, b| a == b,
        "NE" => |a, b| a != b,
        "GT" => |a, b| a > b,
        "GE" => |a, b| a >= b,
        "LT" => |a, b| a < b,
        "LE" => |a, b| a <= b,
        _ => return Err(t("flow.one_comparison").into()),
    };
    let b = r.value(1)?;
    if r.peek().is_some() {
        return Err(t("flow.one_comparison").into());
    }
    if a != b && (a - b).abs() <= NEAR * a.abs().max(b.abs()).max(1.0) {
        return Err(t("flow.too_near").into());
    }
    Ok((compare(a, b), a == b))
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
