//! G4 with no time, or with a time that the control does not take (#105).
//! Provenance: our own hand-written programs; the rules are ncfacts claims (pages in `src/dwell.rs`).

mod common;

use common::run;
use gcode_sim::issue::Severity;

/// The findings on the dwell, which is line 6.
fn dwell(control: &str, block: &str) -> Vec<Severity> {
    let unit = if control == "sinumerik" { "G71" } else { "G21" };
    let p = format!(
        "{unit} G90 G17 G40 G94\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0. Z5.\n{block}\nG0 Z5.\nM30\n"
    );
    let o = run(control, &p, None);
    let at = o.report.issues.iter().filter(|i| i.line == 6);
    let found: Vec<Severity> = at.map(|i| i.severity).collect();
    let error = found.contains(&Severity::Error);
    assert_eq!(o.report.pass, !error, "{control} {block}");
    found
}

#[test]
fn a_dwell_with_no_time() {
    for c in ["linuxcnc", "tormach", "fanuc", "haas", "mach3", "mach4"] {
        for g4 in ["G4", "G04"] {
            assert_eq!(dwell(c, g4), [Severity::Error], "{c}");
        }
    }
    // Centroid takes 0.01 s then (p.244).
    assert_eq!(dwell("centroid", "G4"), []);
    // The facts name the time word, and do not say that it is needed.
    for c in ["mazak", "sinumerik"] {
        assert_eq!(dwell(c, "G4"), [Severity::Warning], "{c}");
    }
}

#[test]
fn a_dwell_with_a_negative_time() {
    for c in ["linuxcnc", "tormach", "haas", "centroid"] {
        assert_eq!(dwell(c, "G4 P-1."), [Severity::Error], "{c}");
    }
    assert_eq!(dwell("centroid", "G4 X-1."), [Severity::Error]);
    for (c, block) in [
        ("fanuc", "G4 P-1"),
        ("fanuc", "G4 X-1."),
        ("mazak", "G4 X-1."),
        ("mach3", "G4 P-1"),
        ("mach4", "G4 U-1."),
        ("sinumerik", "G4 F-1."),
    ] {
        assert_eq!(dwell(c, block), [Severity::Warning], "{c} {block}");
    }
}

#[test]
fn centroid_reads_x_only_without_p() {
    // CNC12 mill manual p.244.
    for block in ["G4 P1. X-1.", "G4 X-1. P1.", "G4 P1. X328."] {
        assert_eq!(dwell("centroid", block), [], "{block}");
    }
    assert_eq!(dwell("centroid", "G4 P-1. X1."), [Severity::Error]);
}

#[test]
fn a_time_outside_the_range_of_the_control_is_a_warning() {
    // Haas: 0.001 to 1000 s (workbook p.32); without a decimal point it is in ms (p.366).
    for block in ["G4 P0", "G4 P0.0005", "G4 P1000.5", "G4 P1000001"] {
        assert_eq!(dwell("haas", block), [Severity::Warning], "{block}");
    }
    for block in ["G4 P1", "G4 P0.001", "G4 P1000.", "G4 P5000"] {
        assert_eq!(dwell("haas", block), [], "{block}");
    }
    // Centroid: 0.01 to 327.67 s (p.244).
    for block in ["G4 P0", "G4 X0.005", "G4 P328"] {
        assert_eq!(dwell("centroid", block), [Severity::Warning], "{block}");
    }
}

#[test]
fn an_ordinary_dwell_has_no_finding() {
    for c in ["linuxcnc", "tormach", "fanuc", "centroid", "haas", "mach3"] {
        assert_eq!(dwell(c, "G4 P1"), [], "{c}");
        assert_eq!(dwell(c, "G4 P1.5"), [], "{c}");
    }
    assert_eq!(dwell("linuxcnc", "G4 P0"), []);
    for c in ["fanuc", "centroid", "mazak", "mach4"] {
        assert_eq!(dwell(c, "G4 X1.5"), [], "{c}");
    }
    assert_eq!(dwell("mach4", "G4 U1.5"), []);
    for block in ["G4 F1.5", "G4 S30"] {
        assert_eq!(dwell("sinumerik", block), [], "{block}");
    }
}
