//! An arc with an R and a centre word (#109): the two give one arc, or it is an error.
//! Provenance: our own programs, with results known by hand; the rules are those of `data/ncfacts`,
//! with their pages in `src/two_centres.rs` and `src/unused_words.rs`.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "centroid", "haas"];
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X10. Y5. Z5.\n";
/// In the stock at X0 Y0 Z-1.
const DOWN: &str = "G0 X0. Y0.\nG1 Z-1. F100.\n";

fn go(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG0 Z5.\nM30\n"), None)
}

fn found(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    // The head and the lines plunge with a flat end mill, which is not what is tested here.
    let all = all.filter(|i| i.severity == severity && i.rule != "feed-plunge");
    all.map(|i| (i.rule, i.line)).collect()
}

/// The lines (the first is line 5) give one error, of this rule, on their last line.
fn refused(controls: &[&str], rule: &'static str, lines: &str) {
    for control in controls {
        let o = go(control, lines);
        let want = (rule, 4 + lines.lines().count());
        assert_eq!(found(&o, Severity::Error), [want], "{control}: {lines}");
        assert!(!o.report.pass, "{control}: {lines}");
    }
}

/// The lines give no error and no warning.
fn clean(controls: &[&str], lines: &str) {
    for control in controls {
        let o = go(control, lines);
        for severity in [Severity::Error, Severity::Warning] {
            assert_eq!(found(&o, severity), [], "{control}: {lines}");
        }
    }
}

/// The lines give no error, and one warning, of this rule, on their last line.
fn warned(controls: &[&str], rule: &'static str, lines: &str) {
    for control in controls {
        let o = go(control, lines);
        let want = (rule, 4 + lines.lines().count());
        assert_eq!(found(&o, Severity::Error), [], "{control}: {lines}");
        assert_eq!(found(&o, Severity::Warning), [want], "{control}: {lines}");
    }
}

#[test]
fn an_arc_with_r_and_another_centre_is_an_error() {
    for arc in [
        "G2 X4. Y0. I-2. R2.",
        "G2 X4. Y0. I2. R3.",
        "G2 X4. Y0. I2. J1. R2.",
        "G3 X4. Y4. I4. R4.",
    ] {
        refused(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
    // Both give the same arc: the minor one, the major one, and with rounded words.
    for arc in [
        "G2 X4. Y0. I2. R2.",
        "G2 X4. Y4. I4. J0. R4.",
        "G2 X4. Y4. I0. J4. R-4.",
        "G3 X6. Y2. I2.293 J3.122 R3.874",
    ] {
        warned(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
    clean(&FIVE, &format!("{DOWN}G2 X4. Y0. R2."));
    clean(&FIVE, &format!("{DOWN}G2 X4. Y0. I2."));
    // The end is almost the start: the centre gives a full circle, the R a very short arc.
    for arc in ["G2 X0.001 I8. R8.", "G3 X0.001 Y0. I8. J0. R8."] {
        refused(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
    // A centre word across the plane is one finding, as with no R (#113); Centroid ignores it (p.274).
    let four = ["linuxcnc", "tormach", "fanuc", "haas"];
    for arc in ["G2 X4. Y0. R2. K5.", "G18 G2 X4. Z-1. R2. J5."] {
        refused(&four, "word-not-read", &format!("{DOWN}{arc}"));
        clean(&["centroid"], &format!("{DOWN}{arc}"));
    }
    warned(&four, "word-not-read", &format!("{DOWN}G2 X4. Y0. R2. K0."));
    clean(&["centroid"], &format!("{DOWN}G2 X4. Y0. R2. K0."));
}

/// Near a half circle a rounded end moves the centre of an R arc far more than the rounding.
#[test]
fn a_rounded_half_circle_with_r_and_a_centre_is_no_error() {
    for arc in [
        "G2 X8.66 Y5. I4.33 J2.5 R5.",
        "G2 X7.071 Y7.071 I3.536 J3.536 R5.",
        "G3 X7.071 Y7.071 I3.536 J3.536 R-5.",
    ] {
        warned(&FIVE, "arc", &format!("{DOWN}{arc}"));
        let o = go("haas", &format!("{DOWN}{arc}"));
        let texts: Vec<_> = o.report.issues.iter().map(|i| &i.text).collect();
        assert!(texts.iter().any(|t| t.contains("mm apart")), "{texts:?}");
    }
    // In inches a step is 0.0001 in: the chord is 0.00012 in short, the centre 0.0077 in off.
    let inch = "G20\nG0 X0. Y0.\nG1 Z-0.04 F4.\nG2 X0.866 Y0.4999 I0.433 J0.25 R0.5";
    warned(&FIVE, "arc", inch);
    // Two arcs that no rounding explains: 0.3 mm off a half circle, and the other side of a quarter.
    for arc in [
        "G2 X10. Y0. I5. J0.3 R5.",
        "G2 X8.66 Y5. I4.33 J2.5 R5.1",
        "G2 X5. Y5. I5. J0. R-5.",
        // Almost a full circle: the rounding of the end can turn all of it, so there is no allowance.
        "G2 X0.001 Y0. I8. J0. R-8.",
    ] {
        refused(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
}

/// Haas uses the centre and not the R (Workbook p.41), so that arc is the one cut there.
#[test]
fn haas_cuts_the_arc_of_the_centre() {
    let last = |control: &str, words: &str| {
        let text = format!("{HEAD}{DOWN}G2 X8.66 Y5. {words}\nM30\n");
        let o = gcode_sim::interp::Options::default();
        let d = gcode_sim::dialect::Dialect::by_name(control).unwrap();
        gcode_sim::interp::interpret(&text, &d, &o).arcs[0].centre
    };
    let (both, r, centre) = ("I4.33 J2.5 R5.", "R5.", "I4.33 J2.5");
    assert_eq!(last("haas", both), last("haas", centre));
    assert_eq!(last("fanuc", both), last("fanuc", r));
    assert_ne!(last("fanuc", r), last("fanuc", centre));
}

/// Correct arcs with an R and a centre, their words rounded to 0.001 mm: none is an error, from a
/// short arc to 340 degrees, and at 180 degrees too, but one that its R alone does not allow.
#[test]
fn no_correct_rounded_arc_is_refused() {
    let o = gcode_sim::interp::Options::default();
    let d = gcode_sim::dialect::Dialect::by_name("fanuc").unwrap();
    for r in [0.5, 2.0, 5.0, 12.7, 50.0, 300.0] {
        for sweep in [
            10.0_f64, 90.0, 170.0, 179.0, 180.0, 181.0, 200.0, 300.0, 340.0,
        ] {
            let mut text = String::from("G21 G90 G17 G94\nT1 M6\nM3 S1000\n");
            for step in 0..60 {
                let at = f64::from(step * 6 + 1).to_radians();
                let (i, j) = (-r * at.cos(), -r * at.sin());
                let end = at + sweep.to_radians();
                let (x, y) = (i + r * end.cos(), j + r * end.sin());
                let sign = if sweep > 180.0 { -r } else { r };
                text += &format!(
                    "G0 X0. Y0. Z5.\nG3 X{x:.3} Y{y:.3} I{i:.3} J{j:.3} R{sign:.3} F100.\n"
                );
            }
            let p = gcode_sim::interp::interpret(&text, &d, &o);
            let bad = p.issues.iter().filter(|i| i.severity == Severity::Error);
            // Its R alone is refused too: the rounding made it shorter than half the chord.
            let short = |i: &&gcode_sim::issue::Issue| i.text.contains("half the chord");
            let (short, bad): (Vec<_>, Vec<_>) = bad.partition(short);
            let near_half = (179.0..=181.0).contains(&sweep);
            assert!(short.is_empty() || near_half, "R{r}, {sweep} degrees");
            assert!(bad.is_empty(), "R{r}, {sweep} degrees: {bad:?}");
            assert_eq!(p.arcs.len() + short.len(), 60);
        }
    }
}
