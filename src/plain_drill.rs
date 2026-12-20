//! The one grammar of a plain drill comment (#54): only a comment that matches it in full may take
//! an assumed point angle. The comment is `(T<n> <name> - DRILL D<size>)` with nothing after the
//! size; each word of the name is `T<n>`, the size again (a decimal or a fraction, with or
//! without `mm`, `in` or `"`, that agrees with D in the program's unit, see [`agrees`]) or one of
//! [`WORDS`]; a unit word must be the program's unit. It lists what is allowed, not what is
//! refused, so a word that it does not know (a tap, a thread, a reamer, an angle, an odd size)
//! assumes nothing. Provenance: our own rule, for CamCraft's tool comments.

/// The words, besides its size and its tool number, that a plain drill's name may have (any
/// case). The page's help and `docs/usage.md` list the same words (a test checks it).
pub const WORDS: &[&str] = &[
    "drill", "spot", "deep", "stub", "jobber", "carbide", "hss", "cobalt", "coated", "mm", "in",
    "inch",
];

/// Whether the tool comment `(T<number> <name> - <kind>)` (its parts after the split at the last
/// ` - `) is a plain drill, and if so whether it is a spot drill and its diameter in the
/// program unit (`inch`: G20).
pub fn read(number: u32, name: &str, kind: &str, inch: bool) -> Option<(f64, bool)> {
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

/// A size of the name: its value, whether it is in inches (`None`: no unit, so the program's),
/// and its decimal places as written (`None`: a fraction, exact).
type Size = (f64, Option<bool>, Option<usize>);

/// Whether a size of the name and D (its value and decimal places, in the program unit) are the
/// same, to the digits that each is written with: each, converted to the other's unit and
/// rounded to the other's places, gives the other (`0.201` and D0.201, `1/4` and D0.25, `13/64`
/// and D0.2031, `6mm` and D0.2362 in G20). `6in` and D6 in G21 do not agree.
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

/// Digits with at most one point, and at least one digit: `6`, `0.201`, `.25`, `6.`.
fn decimal(s: &str) -> bool {
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let points = s.chars().filter(|&c| c == '.').count();
    digits > 0 && points <= 1 && digits + points == s.len()
}

/// The decimal places of a decimal as written: 3 for `0.201`, 0 for `6`.
fn places(s: &str) -> usize {
    s.split_once('.').map_or(0, |(_, f)| f.len())
}

/// A size above 0: a decimal or a fraction of whole numbers, with or without `mm`, `in` or `"`.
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

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn a_size_agrees_with_d_in_the_program_unit_to_the_written_digits() {
        // (name, kind, G20, plain drill)
        let cases = [
            ("T4 T4 0.201 drill", "DRILL D0.201", true, true),
            ("T231 T231 1/4 spot drill", "DRILL D0.25", true, true),
            ("T1 13/64 drill", "DRILL D0.2031", true, true),
            ("T1 13/64 drill", "DRILL D0.203", true, true),
            ("T1 13/64 drill", "DRILL D0.2", true, true),
            ("T1 13/64 drill", "DRILL D0.204", true, false),
            ("T1 6mm drill", "DRILL D6", false, true),
            ("T1 6 mm drill", "DRILL D6", false, true),
            ("T1 6mm drill", "DRILL D0.2362", true, true),
            ("T1 6mm drill", "DRILL D0.236", true, true),
            ("T1 6mm drill", "DRILL D0.24", true, true),
            ("T1 6mm drill", "DRILL D0.25", true, false),
            ("T1 0.25in drill", "DRILL D6.35", false, true),
            ("T1 1/4\" drill", "DRILL D6.35", false, true),
            ("T1 6in drill", "DRILL D6", false, false),
            ("T1 6 in drill", "DRILL D6", false, false),
            ("T1 6 inch drill", "DRILL D6", false, false),
            ("T1 6\" drill", "DRILL D6", false, false),
            ("T1 0.25 mm drill", "DRILL D0.25", true, false),
            ("T1 0.25mm drill", "DRILL D0.25", true, false),
            ("T1 0.20 drill", "DRILL D0.201", true, false),
            ("T1 6.4 drill", "DRILL D6", false, false),
            ("T1 6.0 drill", "DRILL D6", false, true),
            ("T1 118 drill", "DRILL D6", false, false),
        ];
        for (name, kind, inch, plain) in cases {
            let n: u32 = name[1..].split(' ').next().unwrap().parse().unwrap();
            assert_eq!(
                read(n, name, kind, inch).is_some(),
                plain,
                "{name} - {kind}, G20 {inch}"
            );
        }
    }
}
