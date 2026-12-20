//! The tool numbers that a comment names (#54), only to refuse an assumed point angle, so they may
//! name more than a tool comment does. Provenance: our own rule, for the comments of CNC programs.

use std::collections::BTreeSet;

/// A separator: any character that is not an ASCII letter or digit (a space, a tab, `/`, `#`, `:`,
/// `é`...), as the reader of main before #62 split the words of a comment.
fn sep(c: char) -> bool {
    !c.is_ascii_alphanumeric()
}

/// The tool number that a comment begins with, after `(` and any separators ([`sep`]): `T`,
/// `TOOL`, `TOOL NO` or `TOOL NUMBER` in any case, then any separators, then the number, with
/// leading zeros, ended by any character that is not a digit (a letter too): `(T8M6 ...)`,
/// `(TOOL8 ...)`, `( t 08 ...)`, `(Tool No. 8 ...)`, `(T#8 ...)`, `(T/8 ...)`. It reads every
/// comment that main's reader read, and more. A number named later, as in a post's operation
/// header `(OPERATION: 13 Spot T231 - DRILL - G54)`, is not.
pub fn named_tool(comment: &str) -> Option<u32> {
    number_at(comment.trim_start_matches(sep))
}

/// Every tool number that a comment names anywhere, in a form of [`named_tool`] that begins a word
/// (`T` not after a letter: `(M6 tap T8)`, `(TAP D6 TOOL 8)`, `(M6T8 TAP)`), when the comment has
/// a word that begins with `tap` or a thread name ([`is_thread`]). Empty for any other comment, so
/// an operation header such as `(OPERATION: 13 Spot T231 - DRILL - G54)` names none.
pub fn tapping_tools(comment: &str) -> BTreeSet<u32> {
    let words = || comment.split(|c: char| !c.is_ascii_alphanumeric());
    let tap = words().any(|w| w.len() >= 3 && w[..3].eq_ignore_ascii_case("tap"));
    let thread = comment.split_whitespace().any(is_thread) || words().any(is_thread_word);
    if !(tap || thread) {
        return BTreeSet::new();
    }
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

/// The number of a tool name at the start of `s` (see [`named_tool`]).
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

/// A thread named in one word (any case): a metric size and pitch (`M6x1`, `M8X1.25`), or a
/// unified size and threads per inch (`1/4-20`, `#10-32`, `10-24UNC`).
pub fn is_thread(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '#' && c != '.');
    let w = w.to_ascii_lowercase();
    let number = |s: &str| {
        let digits = s.chars().filter(char::is_ascii_digit).count();
        digits > 0 && s.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    if let Some((size, pitch)) = w.strip_prefix('m').and_then(|r| r.split_once('x')) {
        return number(size) && number(pitch);
    }
    let numbered = w.starts_with('#');
    let Some((size, rest)) = w.trim_start_matches('#').split_once('-') else {
        return false;
    };
    let tpi = rest.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let form = &rest[tpi.len()..];
    let tpi_ok = !tpi.is_empty() && tpi.chars().all(|c| c.is_ascii_digit());
    // A size alone and a number (`13-15`) may be a range: a thread only with `#`, a fraction or
    // a thread form after it.
    let size_ok = match size.split_once('/') {
        Some((a, b)) => number(a) && number(b),
        None => number(size) && (numbered || form.starts_with("un")),
    };
    size_ok && tpi_ok
}

/// A word (letters and digits only) that names a thread form: `UNC`, `UNF`, `UNEF`, `UNS`,
/// `NPT`, `NPTF`, `BSP`, `BSPT`, `BSPP`, or a word that begins with `thread`.
fn is_thread_word(w: &str) -> bool {
    let w = w.to_ascii_lowercase();
    const FORMS: &[&str] = &[
        "unc", "unf", "unef", "uns", "npt", "nptf", "bsp", "bspt", "bspp",
    ];
    FORMS.contains(&w.as_str()) || w.starts_with("thread")
}

#[cfg(test)]
mod tests {
    use super::{named_tool, tapping_tools};

    #[test]
    fn a_comment_names_tool_8_in_any_written_form() {
        // (comment, the number it begins with)
        let begins = [
            ("(T8 M6 tap - TAP D6)", Some(8)),
            ("(T8M6 tap - TAP D6)", Some(8)),
            ("(TOOL8 M6 tap - TAP D6)", Some(8)),
            ("(TOOL 8 M6 tap)", Some(8)),
            ("(tool8)", Some(8)),
            ("(  T8 M6 tap)", Some(8)),
            ("( t 08 tap)", Some(8)),
            ("(T08)", Some(8)),
            ("(T0008TAP)", Some(8)),
            ("(T#8 tap)", Some(8)),
            ("(T# 8 tap)", Some(8)),
            ("(T:8 tap)", Some(8)),
            ("(T8: M6 tap)", Some(8)),
            ("(T=8 tap)", Some(8)),
            ("(T-8 tap)", Some(8)),
            ("(T.8 tap)", Some(8)),
            ("(TOOL NO 8 tap)", Some(8)),
            ("(Tool No. 8 tap)", Some(8)),
            ("(TOOL NO.08 tap)", Some(8)),
            ("(TOOL NUMBER 8 tap)", Some(8)),
            ("(tool number: 8 tap)", Some(8)),
            ("(TOOLNO8 tap)", Some(8)),
            ("(TOOL #8 tap)", Some(8)),
            ("(T8)", Some(8)),
            ("(T80 tap)", Some(80)),
            ("(T18 tap)", Some(18)),
            ("(T 80)", Some(80)),
            ("(TAP T8)", None),
            ("(TAP D6)", None),
            ("(OPERATION: 13 Spot T231 - DRILL - G54)", None),
            ("(M6 tap T8)", None),
            ("(XT8 tap)", None),
            ("(TOOLS 8)", None),
            ("(TOOL NOTE 8)", None),
            ("(T)", None),
            ("(T tap)", None),
            ("(T/8 tap)", Some(8)),
            ("(T\t8 tap)", Some(8)),
            ("(-T8 tap)", Some(8)),
            ("(TOOL/NO/8 tap)", Some(8)),
            // Main's reader did not need the `(`.
            ("T8 tap", Some(8)),
        ];
        for (comment, n) in begins {
            assert_eq!(named_tool(comment), n, "{comment}");
        }
    }

    #[test]
    fn a_tapping_comment_names_its_tools_anywhere() {
        // (comment, whether it names T8 as a tool that taps)
        let cases = [
            ("(M6 tap T8)", true),
            ("(m6 TAPPING t8)", true),
            ("(TAP D6 TOOL 8)", true),
            ("(TAP D6 TOOL NO. 08)", true),
            ("(M6T8 TAP)", true),
            ("(T8M6 tap - TAP D6)", true),
            ("(TOOL8 M6 tap - TAP D6)", true),
            ("(Spot T8 M6x1)", true),
            ("(T8 1/4-20 UNC)", true),
            ("(T8 #10-32)", true),
            ("(T8 10-24UNC)", true),
            ("(T8 M8X1.25)", true),
            ("(T8 1/8 NPT)", true),
            ("(T8 thread mill)", true),
            ("(OPERATION: 9 Tap T8 - TAP - G54)", true),
            ("(M6 tap T80)", false),
            ("(M6 tap T18)", false),
            ("(M6 tap XT8)", false),
            ("(M6 tap AT 8)", false),
            ("(OPERATION: 13 Spot T8 - DRILL - G54)", false),
            ("(OPERATION: 14 Drill T8 deep - DRILL - G54)", false),
            ("(T8 drill - DRILL D6)", false),
            ("(T8 M6)", false),
            ("(T8 13-15 deep)", false),
            ("(T8 1/4 spot drill - DRILL D0.25)", false),
        ];
        for (comment, taps) in cases {
            assert_eq!(tapping_tools(comment).contains(&8), taps, "{comment}");
        }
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
    fn every_tool_number_that_main_read_is_still_read() {
        // The review of 1feda37, finding 1: `(T/8 tap)` and `(T<tab>8 tap)` were read by main and
        // not here, so a drill comment of T8 took the assumed angle.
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
                            assert_eq!(named_tool(&c), Some(main), "{c:?}");
                            if tail.contains("tap") {
                                assert!(tapping_tools(&c).contains(&main), "{c:?}");
                            }
                        }
                    }
                }
            }
        }
        // Main read every one, but `TOOL` with no separator (`TOOL8`, which is read here too).
        let n = seps.len();
        assert_eq!(read_by_main, 7 * (2 * n + 3 * (n - 1)) * 3 * 4);
    }
}
