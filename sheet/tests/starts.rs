//! Laser cuts with no lead-in (#25): a start in a move makes no pierce hole. And tabs at a laser's
//! kerf. Provenance: our own programs.

mod common;

use common::*;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

fn laser() -> Config {
    Config {
        control: "grbl-laser".into(),
        sheet: Some(Sheet {
            min: [-5.0, -5.0],
            max: [25.0, 20.0],
        }),
        kerf: Some(0.2),
        resolution: None,
        offset_path: true,
        ..config()
    }
}

fn read_with(body: &str, cfg: &Config) -> Report {
    let text = format!("G21 G90 G94 G17 G40\n{body}M5\nM30\n");
    run(&text, "start.nc", cfg).unwrap().report
}

fn read(body: &str) -> Report {
    read_with(body, &laser())
}

/// Once round a path of 20 by 15 mm, from the middle of its upper side.
const ROUND: &str = "G1 X20. F1000\nY0.\nX0.\nY15.\nX10.\n";

#[test]
fn with_m4_a_contour_needs_no_lead_in() {
    for (name, body, area) in [
        ("line", format!("G0 X10. Y15.\nM4 S800\n{ROUND}"), 293.0),
        (
            "circle",
            "G0 X10. Y15.\nM4 S800\nG2 X10. Y15. I0. J-5. F900\n".into(),
            75.4,
        ),
        (
            "G91 from a corner",
            "G0 X0. Y0.\nM4 S800\nG91\nG1 X20. F900\nY15.\nX-20.\nY-15.\nG90\n".into(),
            293.0,
        ),
        (
            "two passes",
            format!("G0 X10. Y15.\nM4 S800\n{ROUND}{ROUND}"),
            293.0,
        ),
    ] {
        let r = read(&body);
        assert_eq!(rules(&r), NONE, "{name}: {:?}", r.issues);
        let part = of(&r, Kind::Part);
        assert_eq!(part.len(), 1, "{name}");
        assert!((part[0].area_mm2 - area).abs() < 0.5, "{name}");
    }
}

#[test]
fn a_hole_can_start_in_its_own_sharp_corner() {
    // A corner of 30 degrees: most of what lies round it is the part.
    let hole = "G0 X4. Y4.\nM4 S800\nG1 X12. F900\nX10.93 Y8.\nX4. Y4.\n";
    let r = read(&format!("{hole}G0 X10. Y15.\n{ROUND}"));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert_eq!(of(&r, Kind::Part)[0].openings, 1);
}

#[test]
fn with_m3_the_start_on_the_edge_is_a_warning_and_a_pierce_there_an_error() {
    let r = read(&format!("G0 X10. Y15.\nM3 S800\n{ROUND}"));
    assert_eq!(rules(&r), ["start-on-edge"], "{:?}", r.issues);
    assert!(r.pass);
    // The beam stands: a dwell, the same with M4 for the cut, and a program stop.
    for (stand, more) in [
        ("G4 P0.4", None),
        ("G4 P0.4\nM4", None),
        ("M0", Some("stop-with-beam-on")),
    ] {
        let body = format!("G0 X10. Y15.\nG1 F900\nM3 S800\n{stand}\n{ROUND}");
        let r = read(&body);
        let want: Vec<&str> = ["pierce-on-edge"].into_iter().chain(more).collect();
        assert_eq!(rules(&r), want, "{stand}: {:?}", r.issues);
        assert!(!r.pass);
    }
}

#[test]
fn a_start_or_an_end_in_the_part_is_still_an_error() {
    let lead_in = format!("G0 X10. Y10.\nM4 S800\nG1 Y15. F900\n{ROUND}");
    let r = read(&lead_in);
    assert_eq!(rules(&r), ["lead-in-part"], "{:?}", r.issues);
    // Out on the line of the lead-in: the path comes back to its start, but it is no corner.
    let r = read(&format!("{lead_in}Y10.\n"));
    assert_eq!(rules(&r), ["lead-in-part", "lead-out-in-part"]);
    let r = read(&format!("G0 X10. Y15.\nM4 S800\n{ROUND}Y10.\n"));
    assert_eq!(rules(&r), ["lead-out-in-part"], "{:?}", r.issues);
}

#[test]
fn the_beam_on_between_two_contours_is_seen() {
    // From the hole to the outline with G1, where G0 was meant.
    let hole = "G0 X10. Y7.\nM4 S800\nG3 X10. Y7. I-2. J0. F900\n";
    let r = read(&format!("{hole}G1 X10. Y15.\n{ROUND}"));
    assert_eq!(rules(&r), ["cut-through-part"], "{:?}", r.issues);
    let r = read(&format!("{hole}G0 X10. Y15.\n{ROUND}"));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn m3_that_stands_at_the_end_of_a_cut_is_a_warning() {
    let body = |m: &str| {
        format!("G0 X10. Y18.\nG1 F900\nM3 S800\nG4 P0.4\n{m}G1 Y15.\n{ROUND}Y18.\nG4 P5\n")
    };
    let r = read(&body(""));
    assert_eq!(rules(&r), ["dwell-with-beam-on"], "{:?}", r.issues);
    assert_eq!(rules(&read(&body("M4\n"))), NONE);
}

#[test]
fn tabs_hold_past_five_kerfs() {
    // The path stops 1.5 mm before its start: 1.3 mm of metal, more than five kerfs away.
    let body = format!("G0 X10. Y15.\nM4 S800\n{}", ROUND.replace("X10.", "X8.5"));
    let tabs = |w: Option<f64>| {
        let mut cfg = laser();
        cfg.process.tabs = w;
        read_with(&body, &cfg)
    };
    assert_eq!(rules(&tabs(Some(0.5))), ["not-closed"]);
    let r = tabs(Some(2.0));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(r.issues.iter().any(|i| i.rule == "tab"));
    // Without the option, and far over it, it is an open cut.
    for w in [None, Some(0.1)] {
        assert_eq!(rules(&tabs(w)), ["open-cut"], "{w:?}");
    }
}
