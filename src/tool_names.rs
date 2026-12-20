//! The tool numbers that a comment holds (#54), only to refuse an assumed point angle, so they may
//! be more than a tool comment names. Provenance: our own rule, for the comments of CNC programs.

use std::collections::BTreeSet;

/// A separator: any character that is not an ASCII letter or digit (a space, a tab, `/`, `#`, `:`,
/// `é`...), as the reader of main before #62 split the words of a comment.
fn sep(c: char) -> bool {
    !c.is_ascii_alphanumeric()
}

/// Every tool number that a comment holds, anywhere: a `T` that is not after a letter, in any
/// case, then `OOL`, `OOL NO` or `OOL NUMBER` or nothing, then any separators ([`sep`]), then the
/// number with leading zeros, ended by any character that is not a digit (a letter too). So
/// `(T8M6 ...)`, `(TOOL8 ...)`, `( t 08 ...)`, `(Tool No. 8 ...)`, `(T/8 ...)`, `(M6 tap T8)`,
/// `(M6T8 TAP)` and `(OPERATION: 13 Spot T8 - DRILL - G54)` hold 8; `(T80)`, `(XT8)`, `(AT 8)`
/// and `(DEPTH 8)` do not. Every comment that main's reader read holds its number here too.
/// It is not a list of what to refuse: whether a comment that holds a number is understood is
/// the grammar's ([`crate::plain_drill`]).
pub fn tool_numbers(comment: &str) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    let mut before: Option<char> = None;
    for (i, c) in comment.char_indices() {
        if c.eq_ignore_ascii_case(&'t') && !before.is_some_and(|b| b.is_ascii_alphabetic()) {
            out.extend(number_at(&comment[i..]));
        }
        before = Some(c);
    }
    out
}

/// The number of a tool name at the start of `s` (see [`tool_numbers`]).
fn number_at(s: &str) -> Option<u32> {
    let after_t = strip_word(s, "t")?;
    let mut tries = vec![after_t];
    if let Some(after_tool) = strip_word(after_t, "ool") {
        tries.push(after_tool);
        let spaced = after_tool.trim_start_matches(sep);
        tries.extend(
            ["number", "no"]
                .iter()
                .filter_map(|w| strip_word(spaced, w)),
        );
    }
    tries.into_iter().find_map(|rest| {
        let rest = rest.trim_start_matches(sep);
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        rest[..end].parse().ok()
    })
}

/// `s` after `word` (lower case) in any case, with no copy of `s`.
fn strip_word<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    let head = s.get(..word.len())?;
    head.eq_ignore_ascii_case(word).then(|| &s[word.len()..])
}

#[cfg(test)]
mod tests {
    use super::tool_numbers;

    #[test]
    fn a_comment_holds_tool_8_in_any_written_form() {
        // (comment, whether it holds T8)
        let cases = [
            ("(T8 M6 tap - TAP D6)", true),
            ("(T8M6 tap - TAP D6)", true),
            ("(TOOL8 M6 tap - TAP D6)", true),
            ("(TOOL 8 M6 tap)", true),
            ("(tool8)", true),
            ("(  T8 M6 tap)", true),
            ("( t 08 tap)", true),
            ("(T08)", true),
            ("(T0008TAP)", true),
            ("(T#8 tap)", true),
            ("(T# 8 tap)", true),
            ("(T:8 tap)", true),
            ("(T8: M6 tap)", true),
            ("(T=8 tap)", true),
            ("(T-8 tap)", true),
            ("(T.8 tap)", true),
            ("(TOOL NO 8 tap)", true),
            ("(Tool No. 8 tap)", true),
            ("(TOOL NO.08 tap)", true),
            ("(TOOL NUMBER 8 tap)", true),
            ("(tool number: 8 tap)", true),
            ("(TOOLNO8 tap)", true),
            ("(TOOL #8 tap)", true),
            ("(T/8 tap)", true),
            ("(T\t8 tap)", true),
            ("(-T8 tap)", true),
            ("(TOOL/NO/8 tap)", true),
            ("T8 tap", true),
            // Anywhere in the comment.
            ("(TAP T8)", true),
            ("(M6 tap T8)", true),
            ("(M6T8 TAP)", true),
            ("(TAP D6 TOOL NO. 08)", true),
            ("(OPERATION: M6x1-6H T8)", true),
            ("(OPERATION: 13 Spot T8 - DRILL - G54)", true),
            ("(T9 T8)", true),
            // Not T8.
            ("(T80 tap)", false),
            ("(T18 tap)", false),
            ("(T 80)", false),
            ("(M6 tap T80)", false),
            ("(XT8 tap)", false),
            ("(M6 tap AT 8)", false),
            ("(DEPTH 8)", false),
            ("(TOOLS 8)", false),
            ("(TOOL NOTE 8)", false),
            ("(T)", false),
            ("(T tap)", false),
            ("(TAP D6)", false),
            ("(PROGRAM 2004 - CC 2D TEST PART 8)", false),
        ];
        for (comment, holds) in cases {
            assert_eq!(tool_numbers(comment).contains(&8), holds, "{comment}");
        }
        let many: Vec<u32> = tool_numbers("(tap T1 T2 TOOL 3 t04)").into_iter().collect();
        assert_eq!(many, [1, 2, 3, 4]);
    }

    /// `named_tool` of main at 12c97b0 (`src/comments.rs`), as it was: the reference.
    fn main_named_tool(comment: &str) -> Option<u32> {
        let mut words = (comment.split(|c: char| !c.is_ascii_alphanumeric()))
            .filter(|w| !w.is_empty())
            .map(str::to_ascii_lowercase);
        let first = words.next()?;
        let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        let n = match first.strip_prefix('t') {
            Some(d) if digits(d) => d.to_string(),
            _ if first == "t" || first == "tool" => words.next().filter(|d| digits(d))?,
            _ => return None,
        };
        n.parse().ok()
    }

    #[test]
    fn every_tool_number_that_main_read_is_still_held() {
        // The review of 1feda37, finding 1: `(T/8 tap)` and `(T<tab>8 tap)` were read by main and
        // not by 1feda37, so a drill comment of T8 took the assumed angle.
        let seps = [
            "", " ", "  ", "\t", "/", "#", ":", "=", "-", ".", ",", ";", "_", "*", "+", "'", "\"",
            "[", "°", "é", "\u{a0}", " / ", "\t#\t", "-.-", ":/", ".\t",
        ];
        let mut read_by_main = 0;
        for open in ["(", "( ", "(\t", "(/", "(-", "(#", "(é"] {
            for name in ["T", "t", "TOOL", "Tool", "tool"] {
                for sep in seps {
                    for (number, n) in [("8", 8), ("08", 8), ("231", 231)] {
                        for tail in [")", " tap)", "/tap)", "\tM6 tap)"] {
                            let c = format!("{open}{name}{sep}{number}{tail}");
                            let Some(main) = main_named_tool(&c) else {
                                continue;
                            };
                            read_by_main += 1;
                            assert_eq!(main, n, "{c:?}");
                            assert!(tool_numbers(&c).contains(&main), "{c:?}");
                        }
                    }
                }
            }
        }
        // Main read every one, but `TOOL` with no separator (`TOOL8`, which is held here too).
        let n = seps.len();
        assert_eq!(read_by_main, 7 * (2 * n + 3 * (n - 1)) * 3 * 4);
    }
}
