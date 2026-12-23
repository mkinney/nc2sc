//! The repeat count of a canned cycle (#110): the word of each control, the counts that are refused,
//! and M66 in the block of a hole.
//! Provenance: our own programs, with results known by hand; the rules are those of `data/ncfacts`,
//! with their pages in `src/repeat.rs`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X10. Y5. Z5.\n";
const HOLE: &str = "G98 G81 X5. Y5. Z-2. R1. F100.";

fn go(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None)
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// A hole of 2 mm at this X, and Y5.
fn deep(o: &Outcome, x: f64) -> bool {
    h(&o.dexel, x, 5.0) < -1.9
}

#[test]
fn a_count_that_is_not_a_whole_number_from_zero_up_is_an_error() {
    for (control, l) in [
        ("linuxcnc", 'L'),
        ("tormach", 'L'),
        ("haas", 'L'),
        ("fanuc", 'L'),
        ("fanuc", 'K'),
        ("centroid", 'K'),
    ] {
        for n in ["-1", "0.4", "1.5", "1.00000000000000001"] {
            let o = go(control, &format!("{HOLE} {l}{n}"));
            assert_eq!(errors(&o), [("cycle", 5)], "{control} {l}{n}");
        }
        for n in ["1", "2"] {
            let o = go(control, &format!("{HOLE} {l}{n}"));
            assert!(errors(&o).is_empty() && deep(&o, 5.0), "{control} {l}{n}");
        }
    }
}

#[test]
fn a_count_of_zero() {
    // An error on LinuxCNC (p.963) and PathPilot (KB 1100MX p.16); no Centroid fact.
    for (control, zero) in [("linuxcnc", "L0"), ("tormach", "L0"), ("centroid", "K0")] {
        let o = go(control, &format!("{HOLE} {zero}"));
        assert_eq!(errors(&o), [("cycle", 5)], "{control}");
    }
    // It stores the data on FANUC (p.40) and Haas (p.462): no hole here, one at the next X and Y.
    for (control, zero) in [("fanuc", "K0"), ("haas", "L0")] {
        let o = go(control, &format!("{HOLE} {zero}\nX15. Y5."));
        assert_eq!(errors(&o), [], "{control}");
        assert!(!deep(&o, 5.0) && deep(&o, 15.0), "{control}");
    }
    // Haas goes to the X and Y (96-8210 p.465), so the next G91 step starts there. No fact says it
    // of FANUC.
    let step = |zero: &str| format!("{HOLE} {zero}\nG91 X10. R-4. Z-3.");
    let o = go("haas", &step("L0"));
    assert_eq!(errors(&o), []);
    assert!(deep(&o, 15.0) && !deep(&o, 5.0));
    assert_eq!(errors(&go("fanuc", &step("K0"))), [("cycle", 6)]);
}

#[test]
fn centroid_counts_with_k() {
    // CNC12 mill manual p.259; the L of G83 is a dwell (p.267).
    let o = go("centroid", "G91 G99 G81 X-5. R-4. Z-3. K3 F100.\nG90");
    assert_eq!(errors(&o), []);
    assert!(deep(&o, 5.0) && deep(&o, 0.0) && deep(&o, -5.0));
    let o = go("centroid", "G91 G99 G83 X-5. R-4. Z-3. Q1. L3 F100.\nG90");
    assert_eq!(errors(&o), []);
    assert!(deep(&o, 5.0) && !deep(&o, -2.0));
    let o = go("centroid", "G98 G83 X5. Y5. Z-2. R1. Q1. L0 F100.");
    assert!(errors(&o).is_empty() && deep(&o, 5.0));
    let o = go("centroid", &format!("{HOLE} L3"));
    assert_eq!(errors(&o), [("cycle", 5)]);
}

#[test]
fn m66_with_l_in_the_block_of_a_hole_is_an_error() {
    // The L of M66 is its wait mode (LinuxCNC p.982, PathPilot KB 1100MX p.21).
    for control in ["linuxcnc", "tormach"] {
        for l in ["L0", "L3 Q1"] {
            let o = go(control, &format!("{HOLE}\nX15. M66 P1 {l}"));
            assert_eq!(errors(&o), [("cycle", 6)], "{control} {l}");
        }
        for fine in ["M66 P1 L0\nX15.", "X15. M66 P1"] {
            let o = go(control, &format!("{HOLE}\n{fine}"));
            assert!(errors(&o).is_empty() && deep(&o, 15.0), "{control} {fine}");
        }
    }
    // No FANUC fact names M66.
    let o = go("fanuc", &format!("{HOLE}\nX15. M66 P1 L0"));
    assert_eq!(errors(&o), [("cycle", 6)]);
    // M66 is a relay with no L on Haas (96-8210 p.480), so the L is that of the cycle.
    let o = go("haas", &format!("{HOLE}\nX15. M66 L1"));
    assert_eq!(errors(&o), []);
}

#[test]
fn an_l_on_fanuc_is_a_warning() {
    let o = go("fanuc", &format!("{HOLE} L1"));
    assert_eq!(errors(&o), []);
    assert_eq!(o.report.warnings, 1, "{:?}", o.report.issues);
}
