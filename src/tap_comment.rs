//! The one grammar of a tap's comment (#59), as [`crate::plain_drill`] is for a drill. A tool comment
//! `(T<n> <name> - TAP D<size>)` is a tap when its name has the thread once, in full (`M6x1`,
//! `1/4-20`: [`thread`]), its tool number and [`WORDS`], and nothing else. The thread's diameter must
//! agree with D, so a comment that says two sizes gives no tap. It lists what is allowed: a thread
//! form, class, hand or kind of tap that it does not know (`UNF`, `6H`, `LH`, `form`, `NPT`) leaves
//! the tool with no shape, an error, as before. The tap is then checked as one of the tools list
//! (#16).
//! Provenance: our own rule, for CamCraft's tool comments and post headers. The two thread
//! forms are those of #59; their numbers are read as they are written, with no table.

use crate::plain_drill::{agrees, decimal, offset, places, size, whole};
use crate::tools::{Said, Shape, round};

/// The words, besides its thread and its tool number, that a tap's name may have (any case).
pub const WORDS: &[&str] = &[
    "tap",
    "tapping",
    "rigid",
    "spiral",
    "point",
    "flute",
    "plug",
    "bottoming",
    "carbide",
    "hss",
    "cobalt",
    "coated",
];

/// D may differ from the thread's diameter by at most this part of it: our own bound. It is for a D
/// that is rounded to few digits (`1/4-20` and D6 in mm agree in the digits of D, and are two sizes).
const D_TOL: f64 = 0.01;

/// A thread: its major diameter as an exact size, and both numbers in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Thread {
    size: crate::plain_drill::Size,
    d: f64,
    pitch: f64,
}

/// A thread as one word (lower case), its pitch written: `m6x1` (mm), or `1/4-20` and `.25-20`
/// (inch and threads per inch). A whole number before the `-` is no thread: `10-32` is a number
/// size, whose diameter no source here gives.
fn thread(w: &str) -> Option<Thread> {
    let (size, unit, pitch) =
        if let Some((d, p)) = w.strip_prefix('m').and_then(|m| m.split_once('x')) {
            let p = decimal(p).then(|| p.parse::<f64>().ok()).flatten()?;
            (size(d).filter(|s| s.2.is_none())?, 1.0, p)
        } else {
            let (d, tpi) = w.split_once('-')?;
            let tpi = whole(tpi)? as f64;
            let d = Some(d).filter(|d| d.contains(['/', '.']))?;
            (size(d).filter(|s| s.2.is_none())?, 25.4, 25.4 / tpi)
        };
    let (num, den, _, digits) = size;
    let d = num as f64 / den as f64 * unit;
    let good = d.is_finite() && pitch.is_finite() && pitch > 0.0;
    good.then_some(Thread {
        size: (num, den, Some(unit > 1.0), digits),
        d,
        pitch,
    })
}

/// The words of a tap's name: whether each is one of [`WORDS`], the tool number or a thread, with
/// the thread. Two threads are not understood, also when they are the same.
fn words(name: &str, number: u32) -> Option<Option<Thread>> {
    let mut found = None;
    for w in name.split_whitespace() {
        let w = w.to_ascii_lowercase();
        if WORDS.contains(&w.as_str()) || w == format!("t{number}") {
            continue;
        }
        let t = thread(&w)?;
        if found.replace(t).is_some() {
            return None;
        }
    }
    Some(found)
}

/// What a tool comment `(T<number> <name> - TAP D<size>)` says, with the program unit `scale`
/// (25.4 in G20), or `None` when it is not a tap in full. The diameter is the thread's own, not D,
/// which may be rounded.
pub(crate) fn read(number: u32, comment: &str, scale: f64) -> Option<Said> {
    let inner = comment.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (name, spec) = inner.rsplit_once(" - ")?;
    let d = spec.trim().strip_prefix("TAP D").filter(|d| decimal(d))?;
    let t = words(name, number)??;
    let written = (whole(&d.replace('.', ""))?, places(d));
    let near = (d.parse::<f64>().ok()? * scale - t.d).abs() <= D_TOL * t.d;
    (near && agrees(t.size, written, scale > 1.0)).then_some(Said::Tool {
        shape: Shape::Tap(t.pitch),
        d: t.d,
        spot: false,
    })
}

/// Whether what a comment says is a tap.
pub(crate) fn is_tap(said: &Said) -> bool {
    matches!(
        said,
        Said::Tool {
            shape: Shape::Tap(_),
            ..
        }
    )
}

/// Whether `comment` is an operation header of tap `number`, the only other comment that may hold its
/// number: `(OPERATION: <digits> <name> - <DRILL or TAP> - <work offset>)`, whose name has only
/// the words of a tap's name, and a thread only when it is the one of `tap`.
pub(crate) fn header(number: u32, comment: &str, tap: &Said) -> bool {
    let fits = || {
        let inner = comment.trim().strip_prefix('(')?.strip_suffix(')')?;
        let (head, rest) = inner.split_once(' ')?;
        let mut parts = rest.split(" - ");
        let (title, kind, o) = (parts.next()?, parts.next()?, parts.next()?);
        let (digits, name) = title.split_once(' ')?;
        whole(digits)?;
        let same = match (words(name, number)?, tap) {
            (None, _) => true,
            (
                Some(t),
                Said::Tool {
                    shape: Shape::Tap(p),
                    d,
                    ..
                },
            ) => round(t.d) == round(*d) && round(t.pitch) == round(*p),
            _ => false,
        };
        let known = ["DRILL", "TAP"]
            .iter()
            .any(|k| kind.eq_ignore_ascii_case(k));
        let fixed = head.eq_ignore_ascii_case("OPERATION:") && known && offset(o);
        Some(same && fixed && parts.next().is_none())
    };
    fits() == Some(true)
}

#[cfg(test)]
mod tests {
    use super::{header, read};
    use crate::tools::{Said, Shape};

    fn tap(comment: &str, scale: f64) -> Option<(f64, f64)> {
        match read(8, comment, scale)? {
            Said::Tool {
                shape: Shape::Tap(p),
                d,
                ..
            } => Some((d, p)),
            _ => None,
        }
    }

    #[test]
    fn a_tap_is_read_only_in_full() {
        let near = |a: Option<(f64, f64)>, d: f64, p: f64| {
            a.is_some_and(|a| (a.0 - d).abs() < 1e-9 && (a.1 - p).abs() < 1e-9)
        };
        for (comment, scale, d, p) in [
            ("(T8 M6x1 tap - TAP D6)", 1.0, 6.0, 1.0),
            (
                "(T8 T8 m8X1.25 spiral point tap - TAP D8.0)",
                1.0,
                8.0,
                1.25,
            ),
            ("(T8 1/4-20 tap - TAP D0.25)", 25.4, 6.35, 1.27),
            ("(T8 .25-20 - TAP D0.25)", 25.4, 6.35, 1.27),
            // The other unit than the program's, and a D that is rounded.
            ("(T8 M6x1 tap - TAP D0.2362)", 25.4, 6.0, 1.0),
            ("(T8 1/4-20 tap - TAP D6.35)", 1.0, 6.35, 1.27),
            ("(T8 5/16-18 tap - TAP D0.313)", 25.4, 7.9375, 25.4 / 18.0),
        ] {
            assert!(near(tap(comment, scale), d, p), "{comment}");
        }
        for (comment, scale) in [
            // #59: the thread and D are not the same size.
            ("(T8 M3x0.5 tap - TAP D6)", 1.0),
            ("(T8 1/4-20 tap - TAP D6)", 1.0),
            ("(T8 5/16-18 tap - TAP D0.3)", 25.4),
            ("(T8 M6x1 tap - TAP D0.25)", 25.4),
            ("(T8 M6x1 tap - TAP D6)", 25.4),
            // No pitch, no size, or two threads.
            ("(T8 M6 tap - TAP D6)", 1.0),
            ("(T8 tap - TAP D6)", 1.0),
            ("(T8 M6x1 tap)", 1.0),
            ("(T8 M6x1 tap - TAP)", 1.0),
            ("(T8 M6x1 M6x0.75 tap - TAP D6)", 1.0),
            ("(T8 M6x0 tap - TAP D6)", 1.0),
            ("(T8 1/4-0 tap - TAP D0.25)", 25.4),
            ("(T8 M6inx1 tap - TAP D6)", 1.0),
            // What the grammar does not know.
            ("(T8 10-32 tap - TAP D0.19)", 25.4),
            ("(T8 #10-32 tap - TAP D0.19)", 25.4),
            ("(T8 1/4-20 UNF tap - TAP D0.25)", 25.4),
            ("(T8 M6x1-6H tap - TAP D6)", 1.0),
            ("(T8 M6x1 LH tap - TAP D6)", 1.0),
            ("(T8 M6x1 form tap - TAP D6)", 1.0),
            ("(T8 1/4-18 NPT tap - TAP D0.25)", 25.4),
            ("(T8 M6x1 drill-tap - TAP D6)", 1.0),
            ("(T9 M6x1 T9 tap - TAP D6)", 1.0),
            ("(T8 M6x1 tap - TAP D6 LH)", 1.0),
            ("(T8 M6x1 tap - THREAD MILL D6)", 1.0),
        ] {
            assert_eq!(tap(comment, scale), None, "{comment}");
        }
    }

    #[test]
    fn a_header_of_a_tap_is_understood_only_in_full() {
        let said = read(8, "(T8 1/4-20 tap - TAP D0.25)", 25.4).unwrap();
        for (comment, fits) in [
            ("(OPERATION: 16 Rigid tap T8 - DRILL - G54)", true),
            ("(OPERATION: 16 1/4-20 tap T8 - TAP - G54.1 P2)", true),
            ("(OPERATION: 16 1/4-28 tap T8 - TAP - G54)", false),
            ("(OPERATION: 16 Rigid tap T9 - DRILL - G54)", false),
            ("(OPERATION: 16 LH tap T8 - DRILL - G54)", false),
            ("(OPERATION: 16 Rigid tap T8 - POCKET - G54)", false),
            ("(OPERATION: 16 Rigid tap T8 - DRILL - G53)", false),
            ("(OPERATION: 16 Rigid tap T8 - DRILL - G54 - LH)", false),
            ("(T8 is M8x1.25)", false),
        ] {
            assert_eq!(header(8, comment, &said), fits, "{comment}");
        }
    }
}
