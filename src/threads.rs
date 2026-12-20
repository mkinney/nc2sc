//! The tap drill of a thread named in a tap's comment ("1/4-20", "#10-32", "M6x1"), so that the
//! hole under a tap can be checked against the cut stock (#54).
//! Provenance: the tap drill rows of CamCraftLabs `crates/machinability/src/tapdrills.rs` at the
//! commit this crate pins (d026dab, Apache-2.0, the same owner), copied as data and not derived
//! again. That module names its sources: L.S. Starrett, Inch/Metric Tap Drill Sizes and Decimal
//! Equivalents, Bulletin 1317, for the Unified inch threads and their number and letter drills,
//! and the major diameter minus the pitch (Machinery's Handbook, tapping) for ISO metric threads.
//! A thread that is not in these rows gives no tap drill: nothing is guessed.

const MM_PER_INCH: f64 = 25.4;

/// Unified inch threads (UNC and UNF) and their tap drill (inch), from Starrett Bulletin 1317 as
/// that module lists them: No. 50, 43, 36, 29, 25, 21, 7 and 3, and letters F, I, Q and U.
const INCH: [(&str, f64); 17] = [
    ("0-80", 3.0 / 64.0),
    ("2-56", 0.0700),
    ("4-40", 0.0890),
    ("6-32", 0.1065),
    ("8-32", 0.1360),
    ("10-24", 0.1495),
    ("10-32", 0.1590),
    ("1/4-20", 0.2010),
    ("1/4-28", 0.2130),
    ("5/16-18", 0.257),
    ("5/16-24", 0.272),
    ("3/8-16", 5.0 / 16.0),
    ("3/8-24", 0.332),
    ("7/16-14", 0.368),
    ("7/16-20", 25.0 / 64.0),
    ("1/2-13", 27.0 / 64.0),
    ("1/2-20", 29.0 / 64.0),
];

/// ISO metric threads, coarse and fine: (major diameter, pitch), mm. The tap drill is D - P.
const METRIC: [(f64, f64); 30] = [
    (1.6, 0.35),
    (2.0, 0.4),
    (2.5, 0.45),
    (3.0, 0.5),
    (3.5, 0.6),
    (4.0, 0.7),
    (5.0, 0.8),
    (6.0, 1.0),
    (8.0, 1.25),
    (10.0, 1.5),
    (12.0, 1.75),
    (14.0, 2.0),
    (16.0, 2.0),
    (18.0, 2.5),
    (20.0, 2.5),
    (22.0, 2.5),
    (24.0, 3.0),
    (27.0, 3.0),
    (30.0, 3.5),
    (8.0, 1.0),
    (10.0, 1.25),
    (10.0, 1.0),
    (12.0, 1.5),
    (12.0, 1.25),
    (14.0, 1.5),
    (16.0, 1.5),
    (18.0, 1.5),
    (20.0, 1.5),
    (22.0, 1.5),
    (24.0, 2.0),
];

/// The thread named by one word, and its tap drill in mm: `1/4-20`, `#10-32` or `10-32` (an
/// optional `UNC` or `UNF` after it), or `M6x1` (the pitch must be written).
fn word(w: &str) -> Option<(String, f64)> {
    let w = w.to_ascii_lowercase();
    let inch = w.trim_start_matches('#');
    let inch = inch.trim_end_matches("unc").trim_end_matches("unf");
    let inch = inch.trim_end_matches('-');
    if let Some((name, drill)) = INCH.iter().find(|(n, _)| *n == inch) {
        let shown = if name.contains('/') {
            (*name).to_string()
        } else {
            format!("#{name}")
        };
        return Some((shown, drill * MM_PER_INCH));
    }
    let (d, p) = w.strip_prefix('m')?.split_once('x')?;
    let (d, p) = (d.parse::<f64>().ok()?, p.parse::<f64>().ok()?);
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let &(d, p) = METRIC
        .iter()
        .find(|(md, mp)| same(*md, d) && same(*mp, p))?;
    Some((format!("M{d}x{p}"), d - p))
}

/// The first thread named in `text` (words split at spaces), and its tap drill in mm.
pub fn tap_drill(text: &str) -> Option<(String, f64)> {
    text.split_whitespace().find_map(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_threads_give_their_tap_drill() {
        let (name, d) = tap_drill("T51 1/4-20 tap").unwrap();
        assert_eq!(name, "1/4-20");
        assert!((d - 0.201 * 25.4).abs() < 1e-9);
        assert_eq!(tap_drill("#10-32").unwrap().0, "#10-32");
        assert_eq!(tap_drill("10-32UNF").unwrap().0, "#10-32");
        let (name, d) = tap_drill("M6x1 tap").unwrap();
        assert_eq!(name, "M6x1");
        assert!((d - 5.0).abs() < 1e-9);
        // Not in the rows, or no pitch: no tap drill.
        assert!(tap_drill("M6 tap").is_none());
        assert!(tap_drill("M6x0.9").is_none());
        assert!(tap_drill("3/4-10").is_none());
        assert!(tap_drill("1/4 tap").is_none());
    }
}
