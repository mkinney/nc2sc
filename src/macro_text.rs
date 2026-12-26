//! The parts of the text of a macro line: its N or O number, the comments before a setting, and the
//! setting itself (#10, #160).
//! Provenance: our own code; what each control allows is in `macro_line.rs`, with its pages.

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

#[cfg(test)]
mod tests {
    use super::o_number;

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
