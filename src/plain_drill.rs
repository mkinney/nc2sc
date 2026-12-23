//! The one grammar of the comments of a plain drill (#54), in one place: an angle is assumed for a
//! tool only when every comment that holds its number ([`crate::tool_names::tool_numbers`])
//! matches it in full. A tool comment is `(T<n> <name> - DRILL D<size>)` with nothing after the
//! size ([`read`]); each word of the name is `T<n>`, the size again (a decimal or a fraction, with
//! or without `mm`, `in` or `"`, that agrees with D in the program's unit, see [`agrees`]) or one
//! of [`WORDS`]; a unit word must be the program's unit. Any other comment that holds the number
//! must be an operation header `(OPERATION: <digits> <name> - DRILL - <offset>)` whose name has only
//! `T<n>` and [`WORDS`] and whose offset is a work offset ([`header`], [`OFFSETS`], #66). It lists what is allowed, not what is refused, so a word,
//! size, suffix or thread that it does not know (`tap`, `M6x1-6H`, `1/4-20`, `118`) assumes
//! nothing. Provenance: our own rule, for CamCraft's tool comments and post headers.

/// The words, besides its size and its tool number, that a plain drill's name may have (any
/// case). The page's help and `docs/usage.md` list the same words (a test checks it).
pub const WORDS: &[&str] = &[
    "drill", "spot", "deep", "stub", "jobber", "carbide", "hss", "cobalt", "coated", "mm", "in",
    "inch",
];

/// The fixed parts of an operation header, the only other comment that may hold a plain drill's
/// number (any case): `OPERATION:`, then after the name the kind `DRILL`, as in part 4's
/// `(OPERATION: 14 Drill T4 deep - DRILL - G54)`. A work offset follows ([`OFFSETS`],
/// [`OFFSETS_P`]). Nothing wider: no other kind is known to be a plain drill.
pub const HEADER: [&str; 2] = ["OPERATION:", "DRILL"];

/// The work offsets with no P that a header may end in (#66). It is one list for every control: the
/// header is a comment, and its offset says nothing about the tool. G54 to G59: every control of
/// `data/ncfacts`. G59.1 to G59.3: LinuxCNC (LinuxCNC Documentation 2.9.7 p.954) and PathPilot
/// (Tormach KB, Programming - 1100MX p.13).
pub const OFFSETS: [&str; 9] = [
    "G54", "G55", "G56", "G57", "G58", "G59", "G59.1", "G59.2", "G59.3",
];

/// The work offsets `<code> P<n>` that a header may end in, each with its largest n (#66), from
/// `data/ncfacts`: G54.1 P1 to P500 (PathPilot, Tormach KB, Programming - 1100MX p.13; FANUC has at
/// most 300 sets, D74F-0210-PB11/02.1 p.106), G154 P1 to P99 (Haas, 96-8210 Rev V p.355), and G54
/// P1 to P12 (Centroid, CNC12 mill manual p.253).
pub const OFFSETS_P: [(&str, u128); 3] = [("G54.1", 500), ("G154", 99), ("G54", 12)];

/// Whether `s` is a work offset of [`OFFSETS`] or [`OFFSETS_P`], in any case: the code, then for
/// the second list one space and `P` with a number of its range, with no leading zero.
pub(crate) fn offset(s: &str) -> bool {
    let is = |code: &str, c: &str| code.eq_ignore_ascii_case(c);
    let Some((code, p)) = s.split_once(' ') else {
        return OFFSETS.iter().any(|c| is(s, c));
    };
    let number = (p.strip_prefix(['P', 'p']))
        .filter(|n| !n.starts_with('0'))
        .and_then(whole);
    number.is_some_and(|n| OFFSETS_P.iter().any(|&(c, max)| is(code, c) && n <= max))
}

/// The tool number of an operation header ([`HEADER`])
/// `(OPERATION: <digits> <name> - DRILL - <offset>)` whose name is one or more `T<n>` of one number
/// (no leading zero) and words of [`WORDS`], and whose offset is a work offset ([`OFFSETS`],
/// [`OFFSETS_P`]), or `None` for any other comment.
pub fn header(comment: &str) -> Option<u32> {
    let [opening, kind] = HEADER;
    let inner = comment.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (head, rest) = inner.split_once(' ')?;
    let mut parts = rest.split(" - ");
    let (name, k, o) = (parts.next()?, parts.next()?, parts.next()?);
    let fixed = head.eq_ignore_ascii_case(opening) && k.eq_ignore_ascii_case(kind) && offset(o);
    if !fixed || parts.next().is_some() {
        return None;
    }
    let mut words = name.split_whitespace();
    whole(words.next()?)?;
    let mut tool = None;
    for w in words {
        let lower = w.to_ascii_lowercase();
        if WORDS.contains(&lower.as_str()) {
            continue;
        }
        let n: u32 = lower.strip_prefix('t')?.parse().ok()?;
        if lower != format!("t{n}") || tool.is_some_and(|t| t != n) {
            return None;
        }
        tool = Some(n);
    }
    tool
}

/// Whether the tool comment `(T<number> <name> - <kind>)` (its parts after the split at the last
/// ` - `) is a plain drill, and if so whether it is a spot drill and its diameter in the
/// program unit (`inch`: G20).
pub fn read(number: u32, name: &str, kind: &str, inch: bool) -> Option<(f64, bool)> {
    let written = kind.strip_prefix("DRILL D").filter(|d| decimal(d))?;
    let d: f64 = written
        .parse()
        .ok()
        .filter(|d: &f64| d.is_finite() && *d > 0.0)?;
    // D in units of its last place, and its places (`None`: too many digits, so no size agrees).
    let d_exact = whole(&written.replace('.', "")).map(|m| (m, places(written)));
    let mut spot = false;
    for w in name.split_whitespace() {
        let lower = w.to_ascii_lowercase();
        let unit_word = match lower.as_str() {
            "mm" => Some(false),
            "in" | "inch" => Some(true),
            _ => None,
        };
        let same_size = || {
            let s = size(&lower);
            s.zip(d_exact).is_some_and(|(s, d)| agrees(s, d, inch))
        };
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

/// A size of the name, exact: numerator and denominator (above 0), whether it is in inches
/// (`None`: no unit, so the program's), and its decimal places as written (`None`: a fraction).
/// A decimal's numerator is its digits, in units of its last place.
pub(crate) type Size = (u128, u128, Option<bool>, Option<usize>);

/// Whether a size of the name and D (in units of its last place, and its places, in the program
/// unit) are the same, to the digits that each is written with, by one rule: the size, converted
/// to the program unit and rounded half away from zero to D's places, is D; and a decimal size is
/// also D, converted and rounded to the size's places. All in whole numbers, exact: a number too
/// large for them does not agree. So `0.201` and D0.201, `1/4` and D0.25, `13/64` and D0.2031 or
/// D0.203, `6mm` and D0.2362 in G20 agree; `3/2` agrees with D2 and not D1, `2999999/2000000`
/// with D1 and not D2; `6in` and D6 in G21 do not. A size cut off (not rounded) to D's places is
/// not accepted: no tool of part 4 needs it.
pub(crate) fn agrees(s: Size, d: (u128, usize), inch: bool) -> bool {
    same(s, d, inch) == Some(true)
}

/// [`agrees`], or `None` when a number is too large.
fn same((num, den, unit, places): Size, (d, d_places): (u128, usize), inch: bool) -> Option<bool> {
    // The program unit is the size's unit times up / down: 25.4 is 254 / 10.
    let (up, down) = match (unit.unwrap_or(inch), inch) {
        (true, false) => (254, 10),
        (false, true) => (10, 254),
        _ => (1, 1),
    };
    let size_is_d = rounded(&[num, up, ten_to(d_places)?], &[den, down])? == d;
    let d_is_size = match places {
        None => true,
        Some(p) => rounded(&[d, down, ten_to(p)?], &[ten_to(d_places)?, up])? == num,
    };
    Some(size_is_d && d_is_size)
}

/// The product of `top` over the product of `bottom` (above 0), rounded half away from zero, or
/// `None` when a product is too large.
fn rounded(top: &[u128], bottom: &[u128]) -> Option<u128> {
    let product = |xs: &[u128]| xs.iter().try_fold(1u128, |p, &x| p.checked_mul(x));
    let (a, b) = (product(top)?, product(bottom)?);
    // floor((2a + b) / 2b)
    a.checked_mul(2)?
        .checked_add(b)?
        .checked_div(b.checked_mul(2)?)
}

/// 10 to the power `places`, or `None` when too large.
fn ten_to(places: usize) -> Option<u128> {
    10u128.checked_pow(u32::try_from(places).ok()?)
}

/// A whole number written with digits only, or `None` when too large.
pub(crate) fn whole(s: &str) -> Option<u128> {
    (!s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// Digits with at most one point, and at least one digit: `6`, `0.201`, `.25`, `6.`.
pub(crate) fn decimal(s: &str) -> bool {
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let points = s.chars().filter(|&c| c == '.').count();
    digits > 0 && points <= 1 && digits + points == s.len()
}

/// The decimal places of a decimal as written: 3 for `0.201`, 0 for `6`.
pub(crate) fn places(s: &str) -> usize {
    s.split_once('.').map_or(0, |(_, f)| f.len())
}

/// A size above 0: a decimal or a fraction of whole numbers, with or without `mm`, `in` or `"`.
pub(crate) fn size(w: &str) -> Option<Size> {
    let (n, unit) = [("mm", false), ("in", true), ("\"", true)]
        .iter()
        .find_map(|&(u, i)| Some((w.strip_suffix(u)?, Some(i))))
        .unwrap_or((w, None));
    let positive = |s: &str| whole(s).filter(|&v| v > 0);
    match n.split_once('/') {
        Some((a, b)) => Some((positive(a)?, positive(b)?, unit, None)),
        None if decimal(n) => {
            let digits = positive(&n.replace('.', ""))?;
            let p = places(n);
            Some((digits, ten_to(p)?, unit, Some(p)))
        }
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{header, read};

    #[test]
    fn an_operation_header_is_understood_only_in_full() {
        // (comment, the tool it is a drill header of)
        let cases = [
            ("(OPERATION: 13 Spot T231 - DRILL - G54)", Some(231)),
            ("(OPERATION: 14 Drill T4 deep - DRILL - G54)", Some(4)),
            ("(operation: 14 drill t4 - drill - g54)", Some(4)),
            ("(OPERATION: 14 T4 T4 - DRILL - G54)", Some(4)),
            ("(OPERATION: M6x1-6H T8)", None),
            ("(OPERATION: 9 Tap T8 - TAP - G54)", None),
            ("(OPERATION: 9 Tap T8 - DRILL - G54)", None),
            ("(OPERATION: 13 1/4-20 T8 - DRILL - G54)", None),
            ("(OPERATION: 13 M6x1-6H T8 - DRILL - G54)", None),
            ("(OPERATION: 13 Spot T8 118 - DRILL - G54)", None),
            ("(OPERATION: 13 Spot T08 - DRILL - G54)", None),
            ("(OPERATION: 13 Spot T8 T9 - DRILL - G54)", None),
            ("(OPERATION: 13 Spot - DRILL - G54)", None),
            ("(OPERATION: 13a Spot T8 - DRILL - G54)", None),
            ("(OPERATION: Spot T8 - DRILL - G54)", None),
            ("(OPERATION: 13 Spot T8 - SPOT - G54)", None),
            ("(OPERATION: 13 Spot T8 - DRILL - G54 tap)", None),
            ("(OPERATION: 13 Spot T8 - DRILL - G54 - TAP)", None),
            ("(OPERATION: 13 Spot T8 - DRILL-TAP - G54)", None),
            (
                "(OPERATION: 02 Body wall finish T31 - 2D CONTOUR - G54)",
                None,
            ),
            ("(OPERATION 13 Spot T8 - DRILL - G54)", None),
            ("(T8 drill - DRILL D6)", None),
        ];
        for (comment, n) in cases {
            assert_eq!(header(comment), n, "{comment}");
        }
    }

    #[test]
    fn an_operation_header_ends_in_a_work_offset_of_a_control() {
        // #66: each work offset that a post writes, and nothing after or instead of it.
        let taken = [
            "G54",
            "G55",
            "G56",
            "G57",
            "G58",
            "G59",
            "g55",
            "G59.1",
            "G59.2",
            "G59.3",
            "G54.1 P1",
            "G54.1 P48",
            "G54.1 P500",
            "g54.1 p10",
            "G154 P1",
            "G154 P99",
            "G54 P1",
            "G54 P12",
        ];
        for o in taken {
            let c = format!("(OPERATION: 13 Drill T8 - DRILL - {o})");
            assert_eq!(header(&c), Some(8), "{c}");
        }
        let refused = [
            "",
            "G53",
            "G60",
            "G5",
            "G540",
            "G54.1",
            "G54.2",
            "G59.4",
            "G154",
            "G54.1 P0",
            "G54.1 P01",
            "G54.1 P501",
            "G154 P100",
            "G54 P13",
            "G55 P1",
            "G54.1 P",
            "G54.1 48",
            "G54.1P48",
            "G54.1  P48",
            "G54.1 P48 tap",
            "G54.1 P4.8",
            "G55 tap",
            "G55 G56",
            "G55 M6x1-6H",
            "TAP",
            "118",
            "G154 P99999999999999999999999999999999999999999",
        ];
        for o in refused {
            let c = format!("(OPERATION: 13 Drill T8 - DRILL - {o})");
            assert_eq!(header(&c), None, "{c}");
        }
        assert_eq!(header("(OPERATION: 13 Tap T8 - DRILL - G55)"), None);
        assert_eq!(header("(OPERATION: 13 Drill T8 - TAP - G55)"), None);
    }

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
            ("T1 3/2 drill", "DRILL D2", false, true),
            ("T1 3/2 drill", "DRILL D1", false, false),
            ("T1 3/2 drill", "DRILL D1.5", false, true),
            ("T1 1.5 drill", "DRILL D2", false, false),
            ("T1 1/8in drill", "DRILL D3.18", false, true),
            ("T1 1/8in drill", "DRILL D3.17", false, false),
            ("T1 1/8in drill", "DRILL D3.175", false, true),
            ("T1 13/64 drill", "DRILL D0.21", true, false),
            ("T1 13/64 drill", "DRILL D0.20", true, true),
            // The review of 1feda37, finding 2: 1.4999995 rounds to 1, with no added epsilon.
            ("T1 2999999/2000000 drill", "DRILL D2", false, false),
            ("T1 2999999/2000000 drill", "DRILL D1", false, true),
            ("T1 1.4999995 drill", "DRILL D2", false, false),
            ("T1 1.4999995 drill", "DRILL D1.5", false, false),
            ("T1 1.4999995 drill", "DRILL D1", false, false),
            ("T1 3/2 drill", "DRILL D2.0", false, false),
            ("T1 1/8in drill", "DRILL D3.2", false, true),
            ("T1 5/16 drill", "DRILL D0.3125", true, true),
            ("T1 5/16 drill", "DRILL D0.313", true, true),
            ("T1 5/16 drill", "DRILL D0.312", true, false),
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

    #[test]
    fn a_number_too_large_to_compare_does_not_agree() {
        // The review of 1feda37, finding 3: both sides became infinite and compared equal.
        let zeros = |n: usize| "0".repeat(n);
        let long_d = format!("DRILL D6.{}", zeros(309));
        for name in [
            "T1 118/1 drill",
            "T1 6 drill",
            "T1 6/1 drill",
            "T1 6mm drill",
        ] {
            assert!(read(1, name, &long_d, false).is_none(), "{name}");
        }
        let long_size = format!("T1 6.{} drill", zeros(309));
        assert!(read(1, &long_size, "DRILL D6", false).is_none());
        let huge = format!("T1 1{}/1 drill", zeros(60));
        assert!(read(1, &huge, "DRILL D6", false).is_none());
        // Digits that still fit are compared, exactly: 6 to 30 places.
        let fits = format!("DRILL D6.{}", zeros(30));
        assert!(read(1, "T1 6/1 drill", &fits, false).is_some());
        assert!(read(1, "T1 118/1 drill", &fits, false).is_none());
    }
}
