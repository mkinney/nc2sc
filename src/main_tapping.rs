//! Main's own decision of `assumed-angle-tapping` (#54, the review of 7526efb), kept as main had it
//! at 12c97b0: main's comment loop, main's reader (its plain drill grammar, sizes compared in
//! floating point) and main's condition, less one clause: main asked that the tool's comments all
//! agree, so `(T8 tap)` beside `(T8 3/2 drill - DRILL D1)` hid the tapping (the review of
//! c9ca22e); here one plain drill comment is enough. It runs before the reader of #62 and nothing in that
//! reader can remove what it finds; the reader of #62 only decides whether an angle may be
//! assumed. Provenance: our own code, main at 12c97b0 (`src/comments.rs`, `src/plain_drill.rs`).

use std::collections::BTreeMap;

use crate::plain_drill::WORDS;
use crate::tools::{self, AssumedAngles, Said};

/// What main read: each tool comment (line, reading), by tool number.
#[derive(Debug, Default)]
pub(crate) struct MainReading {
    said: BTreeMap<u32, Vec<(usize, Said)>>,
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
    /// A tool comment by main's reader.
    pub(crate) fn note(&mut self, line: usize, comment: &str, scale: f64) {
        if let Some((n, said)) = tools::read_comment_with(comment, scale, read) {
            self.said.entry(n).or_default().push((line, said));
        }
    }

    /// The tools that tap (`tapping`: the tool's first tapping line and code) and have a comment
    /// that gives, by main's reading, a tool with an assumed angle, whatever their other comments
    /// say. Each with the kind of that angle.
    pub(crate) fn tapping(
        &self,
        assume: &AssumedAngles,
        tapping: &BTreeMap<u32, (usize, String)>,
    ) -> BTreeMap<u32, &'static str> {
        let mut out = BTreeMap::new();
        for (&n, seen) in &self.said {
            let mut tools = seen.iter().filter_map(|(l, s)| s.tool(n, *l, assume));
            if let (Some(kind), true) = (tools.find_map(|t| t.assumed), tapping.contains_key(&n)) {
                out.insert(n, kind);
            }
        }
        out
    }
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
