//! Wrong programs that 0.2.0 refuses and that passed after it, and the right ones beside them (#183).
//! Provenance: our own programs; the first of each kind is from the issue.

mod common;

use common::*;
use gcode_sim::issue::Severity;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::{ProcessOptions, place};
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

fn at(places: &[[f64; 2]]) -> Config {
    Config {
        sheet: None,
        resolution: None,
        offset_path: true,
        process: ProcessOptions {
            scrap_at: places.to_vec(),
            ..Default::default()
        },
        ..config()
    }
}

/// A plate of 60 by 40 mm with a notch from X25 to X35, down to Y10. The first cut goes round what
/// is in the notch from X27, `shift` mm to the right.
fn notch(shift: f64) -> [String; 2] {
    let x = |v: f64| format!("X{:.1}", v + shift);
    let [a, b, c, end] = [27.0, 35.0, 25.0, 60.0].map(x);
    let [left, lead, out] = [0.0, -5.0, -4.0].map(x);
    [
        cut(
            &format!("{a} Y46."),
            &format!("G1 Y40. F1000.\n{b}\nY10.\n{c}\nY40.\n{left}\nY0.\n{lead} Y-3."),
        ),
        cut(
            &format!("{out} Y-5."),
            &format!("G1 {left} Y0. F1000.\n{end}\nY40.\n{b}"),
        ),
    ]
}

fn first(r: &Report, rule: &str) -> String {
    let found = r.issues.iter().find(|i| i.rule == rule);
    found.map(|i| i.text.clone()).unwrap_or_default()
}

#[test]
fn a_piece_missed_at_the_mouth_of_a_notch_is_an_error() {
    let r = go_with(&notch(0.0), &at(&[])).report;
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(!r.pass);
    // What is left behind, where, and what to do when it is scrap: the place in the text works.
    let text = first(&r, "not-closed");
    let given = text.split("--scrap-at ").nth(1).unwrap_or_default();
    let q = place("--scrap-at", given).unwrap();
    assert!((25.0..35.0).contains(&q[0]) && (10.0..40.0).contains(&q[1]));
    assert!(text.contains("held by the 2.000 mm"), "{text}");
    let r = go_with(&notch(0.0), &at(&[q])).report;
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
}

#[test]
fn a_place_allows_the_metal_round_it_and_no_other() {
    let two = [notch(0.0), notch(80.0)].concat();
    let r = go_with(&two, &at(&[])).report;
    assert_eq!(rules(&r), ["not-closed"; 2], "{:?}", r.issues);
    let r = go_with(&two, &at(&[[30.0, 20.0]])).report;
    assert_eq!(rules(&r), ["not-closed", "open-cut"], "{:?}", r.issues);
    assert!(!r.pass);
    let r = go_with(&two, &at(&[[30.0, 20.0], [110.0, 20.0]])).report;
    assert_eq!(rules(&r), ["open-cut"; 2], "{:?}", r.issues);
    assert!(r.pass);
    // In the part, in the kerf, and in the skeleton: it allows nothing, and that is said.
    for q in [[10.0, 20.0], [25.0, 20.0], [30.0, 60.0]] {
        let r = go_with(&notch(0.0), &at(&[q])).report;
        assert_eq!(rules(&r), ["not-closed", "scrap-at"], "{:?}", r.issues);
    }
}

#[test]
fn a_place_does_not_allow_a_part_that_did_not_come_out() {
    // The second cut is forgotten, and a plate whose last side stops short.
    let [one, _] = notch(0.0);
    let short = cut(
        "X20. Y36.",
        "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX17.\nY36.",
    );
    for (cuts, q) in [(one, [30.0, 20.0]), (short, [20.0, 15.0])] {
        let r = go_with(&[cuts], &at(&[q])).report;
        assert!(rules(&r).contains(&"not-closed"), "{:?}", r.issues);
        assert!(rules(&r).contains(&"scrap-at"), "{:?}", r.issues);
        assert!(!r.pass);
    }
}

#[test]
fn a_bad_place_is_refused() {
    for v in ["", "1", "1,2,3", "a,2", "nan,1", "1,inf"] {
        assert!(place("--scrap-at", v).is_err(), "{v}");
    }
    assert_eq!(place("--scrap-at", " 1.5, -2 "), Ok([1.5, -2.0]));
    let cfg = Config {
        control: "sodick-mark25".into(),
        ..at(&[[1.0, 1.0]])
    };
    let refused = run("G21\nM30\n", "wire.nc", &cfg).err().unwrap();
    assert!(refused.contains("--scrap-at"), "{refused}");
}

fn laser(kerf: f64, start: &str, path: &str) -> Report {
    let cfg = Config {
        control: "grbl-laser".into(),
        kerf: Some(kerf),
        ..at(&[])
    };
    let text = format!("G21 G90 G94 G17 G40\nG0 {start}\nM4 S800\nG1 F1000.\n{path}M5\nM30\n");
    run(&text, "lead.nc", &cfg).unwrap().report
}

fn is_refused(r: &Report, what: &str) {
    assert!(!r.pass, "{what}: {:?}", r.issues);
    assert_eq!(rules(r), ["cut-after-drop"], "{what}: {:?}", r.issues);
}

/// The kerf is 1 mm, and the contour starts at X60 Y70 behind a flat arc.
fn plate(sides: &str) -> Report {
    laser(
        1.0,
        "X50. Y80.",
        &format!("G3 X60. Y70. I10. J0.\nG1 {sides}Y80.\n"),
    )
}

#[test]
fn a_last_side_that_slants_up_to_the_start_is_an_error() {
    let sides = "G3 X10. Y15. I3. J0.\nG1 X20.\nY0.\nX0.\nY14.92\nX10. Y15.\nY18.\n";
    is_refused(&laser(0.2, "X7. Y18.", sides), "the issue");
    for low in ["69.95", "69.9", "69.5", "69.", "68.6"] {
        // From the corner, from a place far back on the side, and the first side.
        for sides in [
            format!("X120.\nY0.\nX0.\nY{low}\nX60. Y70.\n"),
            format!("X120.\nY0.\nX0.\nY{low}\nX35. Y70.\nX60.\n"),
            format!("X120. Y{low}\nY0.\nX0.\nY70.\nX60.\n"),
        ] {
            is_refused(&plate(&sides), &sides);
        }
    }
}

#[test]
fn a_small_step_far_from_the_start_is_an_error() {
    for sides in [
        // The review's: 25 kerfs back, in a slant, square, and rounded.
        "X120.\nY0.\nX0.\nY69.2\nX33.\nX35. Y70.\nX60.\n",
        "X120.\nY0.\nX0.\nY69.2\nX35.\nY70.\nX60.\n",
        "X120.\nY0.\nX0.\nY69.2\nX34.2\nG3 X35. Y70. I0. J0.8\nG1 X60.\n",
        // Too high, and in the first side.
        "X120.\nY0.\nX0.\nY70.8\nX35.\nY70.\nX60.\n",
        "X90.\nY69.2\nX120.\nY0.\nX0.\nY70.\nX60.\n",
    ] {
        is_refused(&plate(sides), sides);
    }
}

#[test]
fn right_contours_with_a_flat_lead_in_still_pass() {
    for (what, sides) in [
        ("plate", "X120.\nY0.\nX0.\nY70.\nX60.\n"),
        // A side in two moves, a real corner, a chamfer and a notch far from the start.
        ("in two", "X120.\nY0.\nX0.\nY70.\nX30.\nX60.\n"),
        ("step", "X120.\nY0.\nX0.\nY60.\nX30.\nY70.\nX60.\n"),
        ("chamfer", "X120.\nY0.\nX0.\nY68.\nX2. Y70.\nX60.\n"),
        (
            "round",
            "X110.\nG2 X120. Y60. I0. J-10.\nG1 Y0.\nX0.\nY60.\nG2 X10. Y70. I10. J0.\nG1 X60.\n",
        ),
        (
            "half round",
            "X90.\nG2 X90. Y0. I0. J-35.\nG1 X30.\nG2 X30. Y70. I0. J35.\nG1 X60.\n",
        ),
    ] {
        let r = plate(sides);
        assert_eq!(rules(&r), NONE, "{what}: {:?}", r.issues);
        let note =
            |i: &gcode_sim::issue::Issue| i.severity == Severity::Note && i.rule == "flat-lead-in";
        assert!(r.issues.iter().any(note), "{what}");
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
    // A plate that is turned, so that its numbers are rounded.
    for deg in [7.0_f64, 33.3, 58.1, 121.7] {
        let (s, c) = deg.to_radians().sin_cos();
        let p = |x: f64, y: f64| format!("X{:.3} Y{:.3}", x * c - y * s, x * s + y * c);
        let path = format!(
            "G3 {} I{:.3} J{:.3}\nG1 {}\n{}\n{}\n{}\n{}\n{}\n",
            p(60.0, 70.0),
            10.0 * c,
            10.0 * s,
            p(120.0, 70.0),
            p(120.0, 0.0),
            p(0.0, 0.0),
            p(0.0, 70.0),
            p(60.0, 70.0),
            p(60.0, 80.0)
        );
        let r = laser(1.0, &p(50.0, 80.0), &path);
        assert_eq!(rules(&r), NONE, "{deg}: {:?}", r.issues);
    }
}
