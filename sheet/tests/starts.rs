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
    let r = tabs(Some(2.0));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(r.issues.iter().any(|i| i.rule == "tab"));
    // Without the option, and over it, it is an open cut: another cut may do the rest.
    for w in [None, Some(0.1), Some(0.5)] {
        assert_eq!(rules(&tabs(w)), ["open-cut"], "{w:?}");
    }
}

/// A strip of 100 mm by `high` in two halves, with a gap of `gap` in the path of each long side.
fn strip(high: f64, gap: f64) -> String {
    let (a, b) = (50.0 - gap / 2.0, 50.0 + gap / 2.0);
    format!("G0 X{a} Y{high}\nM4 S800\nG1 X0. F1000\nY0.\nX{a}\nG0 X{b}\nG1 X100.\nY{high}\nX{b}\n")
}

#[test]
fn a_narrow_part_in_two_cuts_with_tabs_is_no_error() {
    let sheet = Some(Sheet {
        min: [-5.0, -5.0],
        max: [105.0, 20.0],
    });
    // The last one is under five kerfs high, the one before it is no higher than the tab.
    for (kerf, high, tab) in [
        (0.2, 10.0, 2.0),
        (0.2, 5.0, 1.0),
        (0.2, 1.5, 2.0),
        (1.0, 4.0, 2.0),
    ] {
        let mut cfg = Config {
            sheet,
            kerf: Some(kerf),
            ..laser()
        };
        cfg.process.tabs = Some(tab);
        let r = read_with(&strip(high, tab + kerf), &cfg);
        assert_eq!(rules(&r), ["open-cut"; 2], "{high}: {:?}", r.issues);
        // One half alone is never a tab.
        let one = strip(high, tab + kerf);
        let one = one.split_inclusive('\n').take(5).collect::<String>();
        let r = read_with(&one, &cfg);
        assert!(!r.issues.iter().any(|i| i.rule == "tab"), "{high}");
        assert_eq!(r.errors + r.warnings, 1, "{high}: {:?}", r.issues);
    }
}

#[test]
fn leads_that_share_a_point_in_the_part_are_an_error() {
    let both = ["lead-in-part", "lead-out-in-part"];
    // They cut a triangle out of the part; the last one is smaller than a kerf squared.
    for (start, leave) in [("Y12.", "X13."), ("Y12.", "X7."), ("Y14.6", "X10.3")] {
        let body = |m: &str| {
            let round = ROUND.replace("X10.", leave);
            format!("G0 X10. {start}\n{m} S800\nG1 X10. Y15. F900\n{round}X10. {start}\n")
        };
        for m in ["M3", "M4"] {
            let r = read(&body(m));
            if leave == "X7." {
                // The path does not meet itself: a notch in the outline, whose bottom is the start.
                assert_eq!(r.errors, 0, "{m}: {:?}", r.issues);
                continue;
            }
            let got = rules(&r);
            assert!(both.iter().all(|b| got.contains(b)), "{leave} {m}: {got:?}");
            assert!(!r.pass);
        }
    }
}

#[test]
fn a_feed_in_z_burns_in_one_place() {
    let body = |at: &str, m: &str, z: &str| format!("G0 {at}\n{m} S800\n{z}\n{ROUND}");
    for m in ["M3", "M4"] {
        for z in ["G1 Z0. F60", "G91 G1 Z-2. F60\nG90"] {
            let r = read(&body("X10. Y15. Z2.", m, z));
            assert_eq!(rules(&r), ["pierce-on-edge"], "{m} {z}: {:?}", r.issues);
        }
        // In the scrap it is a pierce like any other.
        let lead = format!("G0 X10. Y18. Z2.\n{m} S800\nG1 Z0. F60\nY15.\n{ROUND}");
        assert_eq!(rules(&read(&lead)), NONE, "{m}");
    }
    // Z is there already, or it moves with the beam off.
    for (at, z) in [("X10. Y15. Z0.", "G1 Z0. F60"), ("X10. Y15. Z2.", "G0 Z0.")] {
        let r = read(&body(at, "M4", z));
        assert_eq!(rules(&r), NONE, "{z}: {:?}", r.issues);
    }
    // The height before it is not known, and between two passes.
    let r = read(&body("X10. Y15.", "M4", "G1 Z0. F60"));
    assert_eq!(rules(&r), ["z-feed-with-beam-on"], "{:?}", r.issues);
    let r = read(&format!(
        "G0 X10. Y15. Z0.\nM4 S800\n{ROUND}G1 Z-1. F60\n{ROUND}"
    ));
    assert_eq!(rules(&r), ["z-feed-with-beam-on"], "{:?}", r.issues);
}

#[test]
fn a_cut_through_a_part_is_seen_after_a_pierce_too() {
    // Two holes, with G1 between them.
    let holes = "G0 X6. Y7.\nG1 F900\nM3 S800\nG4 P0.4\nG1 X7.5\nG3 X7.5 Y7. I-1.5 J0.\nG1 X16.\nG3 X16. Y7. I-1.5 J0.\n";
    let outline = format!("G0 X10. Y18.\nG1\nG4 P0.4\nG1 Y15.\n{ROUND}");
    let r = read(&format!("{holes}{outline}"));
    assert_eq!(rules(&r), ["cut-through-part"], "{:?}", r.issues);
    let apart = holes.replace("G1 X16.", "G0 X14.5\nG1\nG4 P0.4\nG1 X16.");
    let r = read(&format!("{apart}{outline}"));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn arc_leads_that_leave_the_contour_slowly_are_told_from_a_wrong_way_on() {
    // The last side meets the kerf of the lead-in before its end; the part is loose from there on.
    // The path comes back to the end of the lead-in and stays out of the part (#156).
    for (kerf, r) in [(0.2, 1.0), (0.2, 3.0), (0.2, 5.0)] {
        let cfg = Config {
            kerf: Some(kerf),
            ..laser()
        };
        let (x, z, y) = (10.0 - r, 10.0 + r, 15.0 + r);
        let round = format!("G0 X{x} Y{y}\nM4 S800\nG3 X10. Y15. I{r} J0. F900\n{ROUND}");
        let right = format!("{round}G3 X{z} Y{y} I0. J{r}\n");
        let report = read_with(&right, &cfg);
        assert_eq!(rules(&report), NONE, "{kerf} {r}: {:?}", report.issues);
        assert!(report.pass, "{kerf} {r}: {:?}", report.issues);
        assert!(report.issues.iter().any(|i| i.rule == "flat-lead-in"));
        assert_eq!(of(&report, Kind::Part).len(), 1);
        // Past its start and then into the part, and along its edge half a kerf too deep.
        for on in [
            "G1 X14.\nY12.\n".to_string(),
            format!("G1 Y{}\nX16.\nY15.\n", 15.0 - kerf / 2.0),
        ] {
            let report = read_with(&format!("{round}{on}"), &cfg);
            assert!(!report.pass, "{on}: {:?}", report.issues);
            assert!(rules(&report).contains(&"cut-after-drop") || on.contains("Y12."));
        }
    }
}
