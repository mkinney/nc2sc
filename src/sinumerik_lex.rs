//! The words of a SINUMERIK block (#5): `X10`, `X=AC(10)`, `CR=-5` and a few bare words. What is not
//! such a word (a cycle or subprogram call, a frame, a variable, an expression) is given back as
//! refused text, never skipped. Provenance: ncfacts claims (data/ncfacts/sinumerik-828d-mill.jsonl,
//! page-checked), in our own words.

/// The value of a word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Value {
    /// `X10` or `X=10`.
    Plain(f64),
    /// `X=AC(10)`: absolute, for this word only (p.163).
    Ac(f64),
    /// `X=IC(10)`: incremental, for this word only (p.166).
    Ic(f64),
}

/// One word: its address in upper case, and its value. SUPA, MSG and WORKPIECE have none.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Word {
    pub name: String,
    pub value: Option<Value>,
}

/// One line of the program.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Line {
    pub words: Vec<Word>,
    /// The rest of the line, from the first text that is not a word gcode-sim knows.
    pub refused: Option<String>,
    /// The comment, with its `;`.
    pub comment: String,
}

/// The multi-letter addresses that take `=` and a value.
const ADDRESSES: [&str; 2] = ["CR", "TURN"];
/// Calls that move nothing: a message to the operator (p.350), and the blank for the control's own
/// picture (p.881).
const NO_MOVE_CALLS: [&str; 2] = ["MSG", "WORKPIECE"];

/// Splits a line at the first `;` outside quotes: the program text, and the comment (p.18).
fn split_comment(line: &str) -> (&str, &str) {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => return line.split_at(i),
            _ => {}
        }
    }
    (line, "")
}

/// The line is only `%` or `%` and one name, such as `%_N_PART_MPF`, and a comment. With more text
/// it is not a header: that text may be a move.
pub(crate) fn header(line: &str) -> bool {
    let name = split_comment(line).0.trim().strip_prefix('%');
    name.is_some_and(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// The length of the start of `s` whose characters all satisfy `f`.
fn run(s: &str, f: impl Fn(char) -> bool) -> usize {
    s.find(|c| !f(c)).unwrap_or(s.len())
}

/// A decimal number at the start of `s`, and the text after it.
fn number(s: &str) -> Option<(f64, &str)> {
    let sign = usize::from(s.starts_with(['+', '-']));
    let end = sign + run(&s[sign..], |c| c.is_ascii_digit() || c == '.');
    let value = s[..end].parse::<f64>().ok().filter(|v| v.is_finite())?;
    // `1EX3` is a number with an exponent: not read.
    let exponent = s
        .get(end..end + 2)
        .is_some_and(|e| e.eq_ignore_ascii_case("EX"));
    (!exponent).then_some((value, &s[end..]))
}

/// The value after an `=`: a number, or a number in `AC(...)` or `IC(...)`. An operator after it
/// makes it an expression, which is not read.
fn assigned(s: &str) -> Option<(Value, &str)> {
    let s = s.trim_start();
    let kind: Option<fn(f64) -> Value> = match s.get(..2).map(str::to_ascii_uppercase).as_deref() {
        Some("AC") => Some(Value::Ac),
        Some("IC") => Some(Value::Ic),
        _ => None,
    };
    let (value, rest) = match kind {
        Some(kind) => {
            let inner = s[2..].trim_start().strip_prefix('(')?;
            let (v, rest) = number(inner.trim_start())?;
            (kind(v), rest.trim_start().strip_prefix(')')?)
        }
        None => {
            let (v, rest) = number(s)?;
            (Value::Plain(v), rest)
        }
    };
    let next = rest.trim_start().chars().next();
    next.is_none_or(|c| c.is_ascii_alphabetic())
        .then_some((value, rest))
}

/// The text after a bracket that opens at the start of `s`, quotes read as text.
fn after_brackets(s: &str) -> Option<&str> {
    let mut depth = 0_usize;
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(&s[i + 1..]);
                }
            }
            _ => {}
        }
        if depth == 0 {
            return None;
        }
    }
    None
}

/// The arguments of a call are only texts in quotes, and numbers when `numbers`: a variable or an
/// expression in them is not read. `call` is the text with its brackets.
fn literals(call: &str, numbers: bool) -> bool {
    let inner = call.trim_end();
    let Some(inner) = inner.strip_prefix('(').and_then(|c| c.strip_suffix(')')) else {
        return false;
    };
    let mut quoted = false;
    let arguments = inner.split(|c| {
        quoted ^= c == '"';
        c == ',' && !quoted
    });
    let mut all = arguments.map(str::trim);
    all.all(|a| {
        let text = a.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
        a.is_empty()
            || text.is_some_and(|t| !t.contains('"'))
            || (numbers && number(a).is_some_and(|(_, rest)| rest.is_empty()))
    })
}

/// The word at the start of `s` (not empty, no space first), and the text after it.
fn word(s: &str) -> Option<(Word, &str)> {
    let letters = run(s, |c| c.is_ascii_alphabetic());
    let name = s[..letters].to_ascii_uppercase();
    let rest = s[letters..].trim_start();
    let with = |value, rest| {
        let name = name.clone();
        Some((Word { name, value }, rest))
    };
    match letters {
        0 => None,
        1 => {
            if let Some(rest) = rest.strip_prefix('=') {
                let (v, rest) = assigned(rest)?;
                return with(Some(v), rest);
            }
            let (v, rest) = number(rest)?;
            // `X1=0`, `M1=3`, `R1=5` and `X5+R1` are not a word with a number.
            let next = rest.trim_start().chars().next();
            next.is_none_or(|c| c.is_ascii_alphabetic()).then_some(())?;
            with(Some(Value::Plain(v)), rest)
        }
        _ if name == "SUPA" => {
            let next = rest.chars().next();
            next.is_none_or(|c| c.is_ascii_alphabetic()).then_some(())?;
            with(None, rest)
        }
        _ if ADDRESSES.contains(&name.as_str()) => {
            let (v, rest) = assigned(rest.strip_prefix('=')?)?;
            with(Some(v), rest)
        }
        _ if NO_MOVE_CALLS.contains(&name.as_str()) => {
            let after = after_brackets(rest)?;
            let call = &rest[..rest.len() - after.len()];
            literals(call, name == "WORKPIECE").then_some(())?;
            with(None, after)
        }
        _ => None,
    }
}

/// What a refused text may do with the tool: (select one, load one). It is not read, so each
/// spelling counts: `T2`, `T="DRILL"` and `T1=2` select; `M6`, `M=06` and `M1=6` load, and so may an
/// M with a value that is not a plain number (`M=R1`). Texts in quotes do not count.
pub(crate) fn tool_use(text: &str) -> (bool, bool) {
    let parts: Vec<&str> = text.split('"').collect();
    // With an even number of parts, the last quote does not close: its text counts.
    let open = parts.len() - 1 + parts.len() % 2;
    let read = |i: &usize| i.is_multiple_of(2) || *i == open;
    let (mut selects, mut loads) = (false, false);
    for part in (0..parts.len()).filter(read).map(|i| parts[i]) {
        let mut before = ' ';
        for (i, c) in part.char_indices() {
            // `TRANS`, `MCALL` and `P_M6` are names, not an address and its value.
            let name = |c: char| c.is_ascii_alphabetic() || c == '_';
            if matches!(c, 'T' | 't' | 'M' | 'm') && !name(before) {
                let after = part[i + 1..].trim_start();
                if !after.starts_with(name) {
                    let tool = c.eq_ignore_ascii_case(&'T');
                    selects |= tool;
                    loads |= !tool && may_be_six(after);
                }
            }
            before = c;
        }
    }
    (selects, loads)
}

/// The text after an M is a 6, or a value that gcode-sim does not read.
fn may_be_six(after_m: &str) -> bool {
    let digits = |s: &str| run(s, |c| c.is_ascii_digit());
    // `M1=6` is M6 for the first spindle.
    let extended = after_m[digits(after_m)..].trim_start().strip_prefix('=');
    let value = extended.unwrap_or(after_m).trim_start();
    let (number, rest) = value.split_at(digits(value));
    let plain = rest.trim_start().chars().next();
    let plain = plain.is_none_or(|c| c.is_ascii_alphabetic());
    !plain || number.parse::<u32>().map_or(true, |m| m == 6)
}

/// Reads a line. A `/` before it (skipped on the control only when the operator asks, p.18) and a
/// `:` with a block number (p.1180) are taken off.
pub(crate) fn read(line: &str) -> Line {
    let (text, comment) = split_comment(line);
    let mut out = Line {
        comment: comment.trim_end().to_string(),
        ..Line::default()
    };
    let mut rest = text.trim();
    rest = rest.strip_prefix('/').unwrap_or(rest).trim_start();
    if let Some(after) = rest.strip_prefix(':') {
        let digits = run(after, |c| c.is_ascii_digit());
        if digits > 0 {
            rest = after[digits..].trim_start();
        }
    }
    while !rest.is_empty() {
        match word(rest) {
            Some((w, after)) => {
                out.words.push(w);
                rest = after.trim_start();
            }
            None => {
                out.refused = Some(rest.to_string());
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<(String, Option<Value>)> {
        let l = read(line);
        assert_eq!(l.refused, None, "{line}");
        l.words.into_iter().map(|w| (w.name, w.value)).collect()
    }

    fn w(name: &str, value: Value) -> (String, Option<Value>) {
        (name.to_string(), Some(value))
    }

    #[test]
    fn words_with_and_without_an_equals_sign() {
        use Value::{Ac, Ic, Plain};
        assert_eq!(
            words("N10 g1 X-1.5 y=2 Z=AC(3) CR=-4.5 F200 ; X9"),
            [
                w("N", Plain(10.0)),
                w("G", Plain(1.0)),
                w("X", Plain(-1.5)),
                w("Y", Plain(2.0)),
                w("Z", Ac(3.0)),
                w("CR", Plain(-4.5)),
                w("F", Plain(200.0)),
            ]
        );
        assert_eq!(
            words("G90G0X=ic( -1 )Y5"),
            [
                w("G", Plain(90.0)),
                w("G", Plain(0.0)),
                w("X", Ic(-1.0)),
                w("Y", Plain(5.0)),
            ]
        );
        assert_eq!(words("/ G0 SUPA Z0")[1].0, "SUPA");
        assert_eq!(words(":20 T1 M6").len(), 2);
        assert_eq!(words("MSG(\"a ; (b\") M3").len(), 2);
        assert_eq!(read("MSG(\"a;b\") ; c").comment, "; c");
        for call in [
            "MSG()",
            "MSG( \"a, b\" )",
            "WORKPIECE(,\"\",,\"BOX\",112,0,-20.5,-80,0,0,100,100)",
        ] {
            assert_eq!(words(call).len(), 1, "{call}");
        }
    }

    #[test]
    fn what_is_not_a_word_is_given_back_from_there() {
        for (line, from) in [
            ("G1 X=R1 Y5", "X=R1 Y5"),
            ("G1 X=5+R1", "X=5+R1"),
            ("G1 X5+R1", "X5+R1"),
            ("X1=0", "X1=0"),
            ("M1=3 X5", "M1=3 X5"),
            ("R1=5", "R1=5"),
            ("X1EX3", "X1EX3"),
            ("X=1EX3", "X=1EX3"),
            ("X1.2.3", "X1.2.3"),
            ("X", "X"),
            ("X=", "X="),
            ("X=AC(5", "X=AC(5"),
            ("X=ACP(5)", "X=ACP(5)"),
            ("G1 X5 (Z-3)", "X5 (Z-3)"),
            ("CYCLE83(5,0,1,-9)", "CYCLE83(5,0,1,-9)"),
            ("MCALL CYCLE81(5,0,1,-9)", "MCALL CYCLE81(5,0,1,-9)"),
            ("TRANS X10", "TRANS X10"),
            ("G0 SUPA=1", "SUPA=1"),
            ("SUPA1", "SUPA1"),
            ("CR5", "CR5"),
            ("T=\"DRILL\" M6", "T=\"DRILL\" M6"),
            ("MSG(\"a\"", "MSG(\"a\""),
            ("G1 X20 MSG(R1+R2)", "MSG(R1+R2)"),
            ("MSG(\"X\"<<R1)", "MSG(\"X\"<<R1)"),
            ("MSG(\"a\" \"b\")", "MSG(\"a\" \"b\")"),
            ("MSG(5)", "MSG(5)"),
            ("WORKPIECE(,,,\"BOX\",R1)", "WORKPIECE(,,,\"BOX\",R1)"),
            ("WORKPIECE(1+2)", "WORKPIECE(1+2)"),
            ("/1 G0 X5", "1 G0 X5"),
            ("LABEL: G0", "LABEL: G0"),
            ("G0 X5 é", "X5 é"),
            ("X1é", "X1é"),
            ("X1€", "X1€"),
            ("Xé=5", "Xé=5"),
        ] {
            assert_eq!(read(line).refused.as_deref(), Some(from), "{line}");
        }
    }
}
