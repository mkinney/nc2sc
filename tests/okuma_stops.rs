//! The Okuma OSP control (#8): program stops, dwells and helices of a full turn.
//! Provenance: our own hand-written programs; the rules are from ncfacts `okuma-osp-p300` and
//! `okuma-osp-p200m` (pages in `src/okuma_sources.rs`).

mod common;

use common::okuma::{HEAD_LINES, after_head, errors, refused};
use common::rules;

#[test]
fn the_spindle_is_taken_as_stopped_after_m0_and_m1() {
    // A parameter selects if they stop it, so a cut after them needs a new M3 or M4.
    for stop in ["M0", "M1", "M00", "M3 M1"] {
        let o = after_head(&format!("{stop}\nG1 Z-1. F100\n"));
        let want = [("cut-spindle-off", HEAD_LINES + 2)];
        assert_eq!(errors(&o), want, "{stop}: {:?}", o.report.issues);
        assert!(rules(&o).contains(&("program-stop", HEAD_LINES + 1)));
        let o = after_head(&format!("{stop}\nM3\nG1 Z-1. F100\n"));
        assert_eq!(errors(&o), [], "{stop}: {:?}", o.report.issues);
    }
    // They come after the move of their block.
    let o = after_head("G1 Z-1. F100 M0\nG0 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    // A spindle that M5 stopped before needs no note.
    let o = after_head("M5\nM1\n");
    assert!(!rules(&o).iter().any(|r| r.0 == "program-stop"));
}

#[test]
fn a_helix_that_ends_in_the_direction_of_its_start_is_a_full_turn() {
    // The end is up to 0.020 mm nearer to the centre or farther from it, so it is not the start.
    for arc in [
        "G3 X0.01 Y0. Z-1. I5. J0.",
        "G2 X0.01 Y0. Z-1. I5. J0.",
        "G3 X-0.01 Y0. Z-1. I5. J0.",
        "G2 X0.006 Y0.008 Z-1. I3. J4.",
        "G3 X0.006 Y0.008 Z-1. I3. J4.",
        "G91 G3 X0.006 Y0.008 Z-6. I3. J4.",
        "G18 G3 X0.01 Z5. Y1. I5. K0.",
    ] {
        refused(&format!("{arc} F100\n"), "arc");
    }
    // Just under one turn, and a short arc, are helices that the control cuts.
    for arc in ["G2 X0. Y-0.01", "G3 X0. Y0.01", "G3 X0. Y-0.01"] {
        let o = after_head(&format!("{arc} Z4. I5. J0. F100\n"));
        assert_eq!(errors(&o), [], "{arc}: {:?}", o.report.issues);
    }
}

#[test]
fn a_dwell_needs_one_time_above_zero() {
    for body in ["G4\n", "G4 F0\n", "G4 P0.\n", "G4 P-1.\n", "G4 F1. P1.\n"] {
        refused(body, "dwell");
    }
    for body in ["G4 F1.5\n", "G4 P2\n", "G04 P0.5\n"] {
        let o = after_head(body);
        assert_eq!(errors(&o), [], "{body}: {:?}", o.report.issues);
    }
}

#[test]
fn a_dwell_is_from_0_01_to_99999_999_seconds() {
    // The lower one of the two limits of the manuals (#114).
    for word in ["F500000.", "F100000.", "P100000.", "F0.009", "P0.001"] {
        refused(&format!("G4 {word}\n"), "dwell");
    }
    for word in ["F99999.999", "P99999.999", "F0.01", "P0.01"] {
        let o = after_head(&format!("G4 {word}\n"));
        assert_eq!(errors(&o), [], "{word}: {:?}", o.report.issues);
    }
}

#[test]
fn an_r_just_under_half_the_distance_is_refused() {
    // The first distance is sqrt(100.000025) mm, 0.00000125 mm more than 2R.
    for arc in [
        "G2 X10. Y0.005 R5.",
        "G3 X10. Y0.005 R-5.",
        "G2 X10. Y0.001 R5.",
        "G91 G2 X10. Y0.005 R5.",
        "G18 G2 X10. Z5.005 R5.",
    ] {
        refused(&format!("{arc} F100\n"), "arc");
    }
    // Half a turn, where R is half the distance: float rounding is not an error, also far away.
    for (from, arc) in [
        ("X0. Y0.", "X10. Y0. R5."),
        ("X0.1 Y0.2", "X0.7 Y1. R0.5"),
        ("X-7.3 Y11.9", "X4.7 Y6.9 R6.5"),
        ("X40000.1 Y40000.2", "X40000.7 Y40001. R0.5"),
        ("X900000.1 Y900000.2", "X900000.7 Y900001. R0.5"),
        ("X900000.1 Y900000.2", "G91 X0.6 Y0.8 R0.5"),
    ] {
        let o = after_head(&format!("G0 {from}\nG2 {arc} F100\n"));
        let refused = rules(&o).iter().any(|r| r.0 == "arc");
        assert!(!refused, "{from} {arc}: {:?}", o.report.issues);
    }
}
