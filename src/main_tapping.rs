//! Main's own decision of `assumed-angle-tapping` (#54, the review of 7526efb), kept as main had it
//! at 12c97b0: main's comment loop, main's reader (its plain drill grammar, sizes compared in
//! floating point) and main's condition. It runs before the reader of #62 and nothing in that
//! reader can remove what it finds; the reader of #62 only decides whether an angle may be
//! assumed. Provenance: our own code, main at 12c97b0 (`src/comments.rs`, `src/plain_drill.rs`).

use std::collections::BTreeMap;

use crate::plain_drill::WORDS;
use crate::tools::{self, AssumedAngles, Said};

/// What main read: each tool comment (line, reading) and each other comment that main's
/// [`named_tool`] gave a number, by tool number.
#[derive(Debug, Default)]
pub(crate) struct MainReading {
    said: BTreeMap<u32, Vec<(usize, Said)>>,
    named: BTreeMap<u32, Vec<usize>>,
}

/// The comments of a block as main's loop found them: each `(` to the next `)`; an unclosed `(`
/// ends the search.
pub(crate) fn main_comments(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')') else {
            break;
        };
        out.push(&rest[open..open + close + 1]);
        rest = &rest[open + close + 1..];
    }
    out
}

impl MainReading {
    /// Main's `comment_tool`: a tool comment by main's reader, else a comment that main's
    /// [`named_tool`] gives a number.
    pub(crate) fn note(&mut self, line: usize, comment: &str, scale: f64) {
        if let Some((n, said)) = tools::read_comment_with(comment, scale, read) {
            self.said.entry(n).or_default().push((line, said));
        } else if let Some(n) = named_tool(comment) {
            self.named.entry(n).or_default().push(line);
        }
    }

    /// Main's condition: the tools whose comments all agree by main's reading, give a tool with an
    /// assumed angle, and tap (`tapping`: the tool's first tapping line and code). Each with the
    /// kind of its assumed angle.
    pub(crate) fn tapping(
        &self,
        assume: &AssumedAngles,
        tapping: &BTreeMap<u32, (usize, String)>,
    ) -> BTreeMap<u32, &'static str> {
        let mut out = BTreeMap::new();
        for (&n, seen) in &self.said {
            let mut seen = seen.clone();
            if let Some((_, Said::NoAngle { .. })) = seen.first() {
                let other = self.named.get(&n).into_iter().flatten();
                seen.extend(other.map(|&l| (l, Said::Unread)));
                seen.sort_by_key(|(l, _)| *l);
            }
            let Some(&(line, first)) = seen.first() else {
                continue;
            };
            if seen.iter().any(|(_, s)| !s.agrees(&first)) {
                continue;
            }
            let Some(t) = first.tool(n, line, assume) else {
                continue;
            };
            if let (Some(kind), true) = (t.assumed, tapping.contains_key(&n)) {
                out.insert(n, kind);
            }
        }
        out
    }
}

/// Main's `named_tool`: the tool number that a comment begins with, in any case and with any
/// spacing or sign around it.
fn named_tool(comment: &str) -> Option<u32> {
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

/// Main's plain drill grammar (`plain_drill::read` at 12c97b0).
fn read(number: u32, name: &str, kind: &str, inch: bool) -> Option<(f64, bool)> {
    let written = kind.strip_prefix("DRILL D").filter(|d| decimal(d))?;
    let d: f64 = written
        .parse()
        .ok()
        .filter(|d: &f64| d.is_finite() && *d > 0.0)?;
    let d_digits = places(written);
    let mut spot = false;
    for w in name.split_whitespace() {
        let lower = w.to_ascii_lowercase();
        let unit_word = match lower.as_str() {
            "mm" => Some(false),
            "in" | "inch" => Some(true),
            _ => None,
        };
        let same_size = || size(&lower).is_some_and(|s| agrees(s, (d, d_digits), inch));
        let ok = match unit_word {
            Some(u) => u == inch,
            None => lower == format!("t{number}") || same_size() || WORDS.contains(&lower.as_str()),
        };
        if !ok {
            return None;
        }
        spot |= lower == "spot";
    }
    Some((d, spot))
}

/// A size of the name: its value, whether it is in inches, its decimal places as written.
type Size = (f64, Option<bool>, Option<usize>);

/// Main's comparison of a size and D, in floating point.
fn agrees((s, unit, s_digits): Size, (d, d_digits): (f64, usize), inch: bool) -> bool {
    let s_inch = unit.unwrap_or(inch);
    let factor = match (s_inch, inch) {
        (true, false) => 25.4,
        (false, true) => 1.0 / 25.4,
        _ => 1.0,
    };
    let near =
        |a: f64, b: f64, places: usize| (a - b).abs() <= 0.5 * 10f64.powi(-(places as i32)) + 1e-9;
    near(s * factor, d, d_digits) && s_digits.is_none_or(|p| near(d / factor, s, p))
}

fn decimal(s: &str) -> bool {
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let points = s.chars().filter(|&c| c == '.').count();
    digits > 0 && points <= 1 && digits + points == s.len()
}

fn places(s: &str) -> usize {
    s.split_once('.').map_or(0, |(_, f)| f.len())
}

fn size(w: &str) -> Option<Size> {
    let (n, unit) = [("mm", false), ("in", true), ("\"", true)]
        .iter()
        .find_map(|&(u, i)| Some((w.strip_suffix(u)?, Some(i))))
        .unwrap_or((w, None));
    let positive = |s: &str| s.parse::<f64>().ok().filter(|v| *v > 0.0);
    let whole = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    match n.split_once('/') {
        Some((a, b)) if whole(a) && whole(b) => Some((positive(a)? / positive(b)?, unit, None)),
        Some(_) => None,
        None => decimal(n)
            .then(|| positive(n))
            .flatten()
            .map(|v| (v, unit, Some(places(n)))),
    }
}
