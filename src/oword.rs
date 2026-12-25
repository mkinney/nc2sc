//! The O-word lines `sub`, `endsub`, `call` and `return` of LinuxCNC and PathPilot (#9).
//! Provenance: the linuxcnc ncfacts claims O-sub, O-endsub, O-call and O-return (LinuxCNC
//! Documentation (PDF) p.989-995), in our own words; our own code.

/// The most values that a call passes (p.990).
const MAX_VALUES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keyword {
    Sub,
    EndSub,
    Call,
    Return,
}

impl Keyword {
    /// The most values in brackets after the keyword: `endsub` and `return` give one back (p.995).
    fn most_values(self) -> usize {
        match self {
            Keyword::Sub => 0,
            Keyword::EndSub | Keyword::Return => 1,
            Keyword::Call => MAX_VALUES,
        }
    }
}

/// An O-word line of a subroutine.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OWord {
    /// The number without leading zeros, or `<name>`.
    pub name: String,
    /// The digits of the number as written, leading zeros included; 0 for a name.
    pub digits: usize,
    pub keyword: Keyword,
    /// The text of the values in brackets, without the brackets.
    pub values: Vec<String>,
    /// The line has a comment too, which LinuxCNC leaves undefined (p.989).
    pub comment: bool,
}

/// Reads `o<name> sub`, `endsub`, `call` or `return`; spaces and case do not count. Any other
/// O-word (`if`, `while`, `repeat`, a computed `o[..]`) is `None`, and stays a macro statement.
/// So is a line with anything after the keyword but its values: a move there must not get lost.
/// The values are read when the call is run (`subprogram.rs`).
pub(crate) fn oword(text: &str) -> Option<OWord> {
    let mut code = String::new();
    let (mut depth, mut comment) = (false, false);
    for c in text.chars() {
        match c {
            ';' if !depth => {
                comment = true;
                break;
            }
            '(' => (depth, comment) = (true, true),
            ')' => depth = false,
            c if depth || c.is_whitespace() => {}
            c => code.push(c.to_ascii_lowercase()),
        }
    }
    let mut rest = code.trim_start_matches('/');
    if let Some(after) = rest.strip_prefix('n') {
        rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let rest = rest.strip_prefix('o')?;
    let (name, digits, rest) = if rest.starts_with('<') {
        let end = rest.find('>')? + 1;
        (rest[..end].to_string(), 0, &rest[end..])
    } else {
        let end = rest.find(|c: char| !c.is_ascii_digit())?;
        let n: u64 = rest[..end].parse().ok()?;
        (n.to_string(), end, &rest[end..])
    };
    let words = [
        ("sub", Keyword::Sub),
        ("endsub", Keyword::EndSub),
        ("call", Keyword::Call),
        ("return", Keyword::Return),
    ];
    let (after, keyword) = words
        .into_iter()
        .find_map(|(w, k)| Some((rest.strip_prefix(w)?, k)))?;
    let values = values(after)?;
    (values.len() <= keyword.most_values()).then_some(OWord {
        name,
        digits,
        keyword,
        values,
        comment,
    })
}

/// The start or the end of a subroutine, with its name (`<edge>`, or a number without leading zeros).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubLine {
    Start(String),
    End(String),
}

/// Reads a line `o<name> sub` or `o<name> endsub`. The name does not count for what the line is:
/// `o<endsub_a> sub` starts one, and `o<sub_a> call` is neither.
pub fn sub_line(text: &str) -> Option<SubLine> {
    let word = oword(text)?;
    match word.keyword {
        Keyword::Sub => Some(SubLine::Start(word.name)),
        Keyword::EndSub => Some(SubLine::End(word.name)),
        Keyword::Call | Keyword::Return => None,
    }
}

/// The values `[..]` that the text is, `None` when anything else is in it.
fn values(mut text: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    while !text.is_empty() {
        let (value, after) = text.strip_prefix('[')?.split_once(']')?;
        if !is_value(value) {
            return None;
        }
        found.push(value.to_string());
        text = after;
    }
    Some(found)
}

/// A number, or a parameter `#5` or `#<name>`. A formula is not read.
fn is_value(v: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(p) = v.strip_prefix('#') {
        let name = p.strip_prefix('<').and_then(|n| n.strip_suffix('>'));
        return digits(p) || name.is_some_and(|n| !n.is_empty() && !n.contains(['<', '>', '[']));
    }
    let number = v.strip_prefix(['-', '+']).unwrap_or(v);
    // Digits with at most one point: `parse` alone would take `inf` and `1e5` too.
    digits(&number.replacen('.', "", 1))
}
