//! I, J, K and L in a canned cycle or beside one, K on a Mazak full circle with an R, and the L of
//! M59 on PathPilot (#113). Our own short programs.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

/// Five lines and a retract; the case comes on line 6.
fn case(control: &str, lines: &str) -> Outcome {
    let start = if control.starts_with("mach") {
        "G91.1 G98 G21 G90 G17"
    } else {
        "G21 G90 G17"
    };
    let text =
        format!("{start}\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nF100.\n{lines}\nG80\nG0 Z5.\nM30\n");
    run(control, &text, None)
}

fn lost(o: &Outcome, severity: Severity) -> Vec<usize> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == severity && i.rule == "word-not-read")
        .map(|i| i.line)
        .collect()
}

#[test]
fn a_centre_word_that_the_cycle_does_not_read_is_an_error() {
    for control in [
        "linuxcnc", "tormach", "fanuc", "haas", "centroid", "grblhal", "mach3", "mach4", "mazak",
    ] {
        let o = case(control, "G81 X5. Y0. Z-2. R1. I5.");
        assert_eq!(lost(&o, Severity::Error), [6], "{control}");
        assert!(!o.report.pass, "{control}");
        // A zero changes nothing if it is left out.
        let o = case(control, "G81 X5. Y0. Z-2. R1. I0.");
        assert_eq!(lost(&o, Severity::Error), [0; 0], "{control}");
        assert_eq!(lost(&o, Severity::Warning), [6], "{control}");
        let o = case(control, "G81 X5. Y0. Z-2. R1.");
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
    }
    // Beside a G4, which leaves the axis words to the cycle.
    for control in ["linuxcnc", "tormach", "haas", "mach3"] {
        let o = case(control, "G4 P1 G81 X5. Z-2. R1. I5.");
        assert_eq!(lost(&o, Severity::Error), [6], "{control}");
        let o = case(control, "G81 X0. Z-2. R1.\nG4 P1 X5. J5.");
        assert_eq!(lost(&o, Severity::Error), [7], "{control}");
    }
}

#[test]
fn a_cycle_keeps_the_words_that_its_control_reads() {
    for (control, lines) in [
        ("fanuc", "G91 G81 X5. Z-2. R-4. K3"),
        ("fanuc", "G83 X5. Z-2. R1. Q1. I200."),
        ("fanuc", "G84 X5. Z-2. R1. J1000"),
        ("centroid", "G81 X5. Z-2. R1. K1"),
        ("haas", "G83 X5. Z-2. R1. I1. J0.1 K0.2"),
        ("haas", "G73 X5. Z-2. R1. I1. J0.1 K0.2"),
        ("haas", "G4 P1. G83 X5. Z-2. R1. I1. J0.1 K0.2"),
        ("haas", "G84 X5. Z-2. R1. J2"),
        ("haas", "G76 X5. Z-2. R1. I0.1 J0.1"),
        ("mach4", "G84.2 X5. Z-2. R1. J1000"),
    ] {
        let o = case(control, lines);
        assert_eq!(lost(&o, Severity::Error), [0; 0], "{control} {lines}");
    }
}

#[test]
fn an_l_beside_a_dwell_is_of_the_cycle_that_the_block_runs() {
    for control in ["linuxcnc", "tormach", "haas", "mach3"] {
        let o = case(control, "G81 X0. Z-2. R1.\nG4 P1 X5. L2");
        assert_eq!(lost(&o, Severity::Error), [0; 0], "{control}");
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        // No hole is drilled here.
        let o = case(control, "G81 X0. Z-2. R1.\nG4 P1 L2");
        assert_eq!(lost(&o, Severity::Error), [7], "{control}");
    }
    // The X is the time.
    let o = case("fanuc", "G81 X0. Z-2. R1.\nG4 X5. L2");
    assert_eq!(lost(&o, Severity::Error), [7]);
}

#[test]
fn k_on_a_mazak_full_circle_is_lost_also_with_an_r() {
    let arc = |end: &str| format!("G0 X5.\nG1 Z-1.\nG2 {end} Y0. I-5. R5. K1.");
    // A full circle takes I, J and K, and not the R (MATRIX p.52); another arc takes the R.
    let o = case("mazak", &arc("X5."));
    assert_eq!(lost(&o, Severity::Error), [8]);
    let o = case("mazak", &arc("X-5."));
    assert_eq!(lost(&o, Severity::Error), [0; 0]);
}

#[test]
fn the_l_of_m59_selects_a_profile_on_pathpilot_only() {
    let o = case("tormach", "G1 M59 L2 X5.");
    assert_eq!(lost(&o, Severity::Error), [0; 0]);
    let o = case("linuxcnc", "G1 M59 L2 X5.");
    assert_eq!(lost(&o, Severity::Error), [6]);
}
