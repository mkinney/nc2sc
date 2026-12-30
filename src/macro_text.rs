//! The parts of the text of a macro line: its N or O number, the comments before a setting, and the
//! setting itself (#10, #160).
//! Provenance: our own code; what each control allows is in `macro_line.rs`, with its pages.

use crate::functions::{Function, after_name};

/// The largest program number that is read, as in `calls.rs`.
const MAX_NUMBER: u64 = 99_999_999;

/// The O number that a macro line starts with (`O50 #1=-2.`, `O50 G1 Z#1`), and the text after it.
/// An O-word of LinuxCNC and PathPilot (`o50 if [..]`) is `None`: a keyword has two letters or more,
/// and a word has one.
pub(crate) fn o_number(text: &str) -> Option<(u64, &str)> {
    let text = after_comments(text.trim_start_matches(['/', ' ', '\t']));
    let after = text.strip_prefix(['O', 'o'])?.trim_start();
    let end = after.find(|c: char| !c.is_ascii_digit())?;
    let n = after[..end].parse().ok().filter(|n| *n <= MAX_NUMBER)?;
    let rest = after[end..].trim_start();
    let mut next = after_comments(rest).chars().filter(|c| !c.is_whitespace());
    let word = match (next.next()?, next.next()) {
        ('#', _) => true,
        (a, Some(b)) => a.is_ascii_alphabetic() && !b.is_ascii_alphabetic(),
        _ => false,
    };
    word.then_some((n, rest))
}

/// The text of a block after its N number.
pub(crate) fn after_number(text: &str) -> &str {
    let after = text.strip_prefix(['N', 'n']).map(str::trim_start);
    let digits = after.filter(|t| t.starts_with(|c: char| c.is_ascii_digit()));
    digits.map_or(text, |t| {
        t.trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start()
    })
}

/// The text after the comments in brackets that it starts with.
pub(crate) fn after_comments(mut text: &str) -> &str {
    text = text.trim_start();
    while text.starts_with('(') {
        text = text.find(')').map_or("", |i| text[i + 1..].trim_start());
    }
    text
}

/// Nothing but comments is left.
pub(crate) fn only_comments(text: &str) -> bool {
    let rest = after_comments(text);
    rest.is_empty() || rest.starts_with(';')
}

/// The line has a `=` outside its comments: it may set a variable.
pub(crate) fn sets(text: &str) -> bool {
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

/// The text has the form `#1=value`, with nothing but a comment after it. The values are not worked
/// out: `#1=[2/#3]` has the form also when `#3` is zero.
pub(crate) fn is_setting(text: &str) -> bool {
    let Some((left, right)) = text.split_once('=') else {
        return false;
    };
    left.starts_with('#')
        && !left.contains(['(', ';'])
        && is_formula(left, "")
        && is_formula(right, "+-*")
}

/// Values and functions with operators between them, only those of `bare` outside brackets, and the
/// `/` of `ATAN[a]/[b]`.
fn is_formula(text: &str, bare: &str) -> bool {
    let (mut rest, mut depth, mut value) = (text.trim_start(), 0_usize, true);
    let (mut before, mut signed) = (' ', false);
    // The value that is read outside brackets is an ATAN with one bracket.
    let mut atan = false;
    while let Some(c) = rest.chars().next() {
        let number = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
        let (digits, after) = rest.split_at(number.unwrap_or(rest.len()));
        if !value && depth == 0 && (c == '(' || c == ';') {
            return only_comments(rest);
        }
        if value
            && !signed
            && before != '#'
            && let Some((f, after)) = after_name(rest)
        {
            (rest, before) = (after, c);
            atan |= depth == 0 && f == Function::Atan;
            continue;
        }
        let fits = match c {
            '0'..='9' | '.' if value => {
                value = false;
                let points = digits.matches('.').count();
                digits != "." && points < 2 && (points == 0 || before != '#')
            }
            '#' => value,
            '[' if value => {
                depth += 1;
                true
            }
            '-' | '+' if value => {
                let first = !signed && before != '#';
                signed = true;
                first
            }
            ']' if !value && depth > 0 => {
                depth -= 1;
                true
            }
            '+' | '-' | '*' | '/' if !value => {
                value = true;
                let second = c == '/' && atan && rest[1..].trim_start().starts_with('[');
                atan &= depth > 0;
                depth > 0 || second || bare.contains(c)
            }
            _ => false,
        };
        if !fits {
            return false;
        }
        signed &= matches!(c, '-' | '+') && value;
        before = c;
        let step = if digits.is_empty() { &rest[1..] } else { after };
        rest = step.trim_start();
    }
    !value && depth == 0
}

#[cfg(test)]
mod tests {
    use super::{is_setting, o_number};

    #[test]
    fn the_form_of_a_setting() {
        for yes in [
            "#1=2.",
            "#1 = -#2 (a)",
            "#[#2+1]=[[#3-1]/#4]*2",
            "##1=[-1+.5];x",
            "#1=2*-3--4",
            "#2=SIN[3]",
            "#2=2.*fix [#1/3]+1 (n)",
            "#2=[ATAN[#1]/[#3]]",
            "#2=ATAN[1.]/[1.]",
            "#2=2.*atn [[#1-1]*2] / [#3]+1 (n)",
            "#2=ATAN[#1]/[#3]-ATAN[#3]/[#1]",
        ] {
            assert!(is_setting(yes), "{yes}");
        }
        for no in [
            "#1",
            "G0 X5.",
            "#1=",
            "#2=[3 FOO",
            "#2=3 #3=4",
            "#2=3 4",
            "#2=3/4",
            "#2=[3",
            "#2=3]",
            "#2=1..2",
            "#2=.",
            "#2=#1.5",
            "#2=1+",
            "#2=--1",
            "#2+1=3",
            "#=3",
            "#2=SIN",
            "#2=SIN 3",
            "#2=SINE[3]",
            "#2=-SIN[3]",
            "#2=#SIN[3]",
            "#2=3 SIN[3]",
            "#2=SIN[]",
            "#2=SIN[3",
            "#2=ATAN[1.]/2",
            "#2=ATAN[1.]/#3",
            "#2=ATAN[1.]/[2.]/[3.]",
            "#2=ATAN[1.]*2/[3.]",
            "#2=ATAN[1.]+[2.]/[3.]",
            "#2=SIN[ATAN[1.]]/[2.]",
            "#2=[ATAN[1.]]/[2.]",
            "#2=TAN[1.]/[2.]",
            "#2=ATAN[1.]/[]",
            "#2=ATAN[1.]/",
            "#2=é",
            "#2;=3",
        ] {
            assert!(!is_setting(no), "{no}");
        }
    }

    #[test]
    fn the_o_number_of_a_macro_line() {
        assert_eq!(o_number("O50 #1=-2."), Some((50, "#1=-2.")));
        assert_eq!(o_number("/ o0050#1=-2."), Some((50, "#1=-2.")));
        assert_eq!(o_number("O50 (a) #1=2."), Some((50, "(a) #1=2.")));
        assert_eq!(o_number("O50 G1 Z#1"), Some((50, "G1 Z#1")));
        assert_eq!(o_number("(slot) O50 #1=-2."), Some((50, "#1=-2.")));
        for other in [
            "o50 sub",
            "o50 if [#1 GT 2]",
            "o50 while [#1]",
            "o50 do",
            "o50 call [#1]",
            "o<a> sub",
            "o#1 call",
            "O5.0 #1=2.",
            "#1=5.",
            "O50",
            "O50 (#1=2.)",
            "O50 [1]",
            "o999999999999 #1=2.",
        ] {
            assert_eq!(o_number(other), None, "{other}");
        }
    }
}
