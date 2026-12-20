//! The one grammar of a plain drill comment (#54): only a comment that matches it in full may take
//! an assumed point angle. The comment is `(T<n> <name> - DRILL D<size>)` with nothing after the
//! size; each word of the name is `T<n>`, the size again (a decimal or a fraction, with or
//! without `mm`, `in` or `"`, equal to D to 4 decimals) or one of [`WORDS`]. It lists what is
//! allowed, not what is refused, so a word that it does not know (a tap, a thread, a reamer, an
//! angle, an odd size) assumes nothing. Provenance: our own rule, for CamCraft's tool comments.

/// The words, besides its size and its tool number, that a plain drill's name may have (any
/// case). The page's help and `docs/usage.md` list the same words (a test checks it).
pub const WORDS: &[&str] = &[
    "drill", "spot", "deep", "stub", "jobber", "carbide", "hss", "cobalt", "coated", "mm", "in",
    "inch",
];

/// Whether the tool comment `(T<number> <name> - <kind>)` (its parts after the split at the last
/// ` - `) is a plain drill, and if so whether it is a spot drill and its diameter in the
/// program unit.
pub fn read(number: u32, name: &str, kind: &str) -> Option<(f64, bool)> {
    let d = kind.strip_prefix("DRILL D").filter(|d| decimal(d))?;
    let d: f64 = d.parse().ok().filter(|d: &f64| d.is_finite() && *d > 0.0)?;
    let mut spot = false;
    for w in name.split_whitespace() {
        let lower = w.to_ascii_lowercase();
        let same_size = size(&lower).is_some_and(|s| (s * 1e4).round() == (d * 1e4).round());
        let ok = lower == format!("t{number}") || same_size || WORDS.contains(&lower.as_str());
        if !ok {
            return None;
        }
        spot |= lower == "spot";
    }
    Some((d, spot))
}

/// Digits with at most one point, and at least one digit: `6`, `0.201`, `.25`, `6.`.
fn decimal(s: &str) -> bool {
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let points = s.chars().filter(|&c| c == '.').count();
    digits > 0 && points <= 1 && digits + points == s.len()
}

/// A size above 0: a decimal or a fraction of whole numbers, with or without `mm`, `in` or `"`.
fn size(w: &str) -> Option<f64> {
    let n = ["mm", "in", "\""]
        .iter()
        .find_map(|u| w.strip_suffix(u))
        .unwrap_or(w);
    let positive = |s: &str| s.parse::<f64>().ok().filter(|v| *v > 0.0);
    let whole = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    match n.split_once('/') {
        Some((a, b)) if whole(a) && whole(b) => Some(positive(a)? / positive(b)?),
        Some(_) => None,
        None => decimal(n).then(|| positive(n)).flatten(),
    }
}
