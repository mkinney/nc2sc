//! The last side of a contour (#25, #26): beside the lead-in it ends the edge of the part, beside the
//! first side it takes the edge off a part that is loose. And feed moves with the beam off.
//! Provenance: our own programs.

mod common;

use common::*;
use nc2sc_sheet::codes::Jet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

fn on(control: &str, kerf: f64) -> Config {
    let jet = Jet {
        water: Some([10, 11]),
        abrasive: Some([12, 13]),
    };
    Config {
        control: control.into(),
        sheet: None,
        kerf: Some(kerf),
        resolution: None,
        offset_path: true,
        process: ProcessOptions {
            jet: if control == "waterjet-iso" {
                jet
            } else {
                Jet::default()
            },
            ..ProcessOptions::default()
        },
        ..config()
    }
}

/// One cut from `at` with the codes of the control.
fn read(control: &str, kerf: f64, at: &str, path: &str) -> Report {
    let (first, last) = match control {
        "tormach-plasma" => ("G15\nG16\nG1 F2000.\n", "M205\nG30\n"),
        "waterjet-iso" => ("M10\nG4 P0.3\nM12\nG4 P0.8\nG1 F300.\n", "M13\nM11\n"),
        _ => ("M4 S800\nG1 F1000.\n", "M5\n"),
    };
    let text = format!("G21 G90 G17 G40\nG0 {at}\n{first}{path}{last}M30\n");
    run(&text, "side.nc", &on(control, kerf)).unwrap().report
}

fn plasma(at: &str, path: &str) -> Report {
    read("tormach-plasma", 1.5, at, path)
}

/// Down to the start X50 Y60 and round 100 by 60 mm, up to the last side.
const SIDES: &str = "Y60.\nX100.\nY0.\nX0.\n";
/// The same with an arc of 3 mm, from X47 Y63.
const ARC: &str = "G3 X50. Y60. I3. J0.\nG1 X100.\nY0.\nX0.\n";

#[test]
fn a_last_side_that_is_too_low_cuts_a_loose_part() {
    for (y, x) in [(59.0, 75.0), (59.0, 84.0), (59.7, 75.0), (58.6, 75.0)] {
        let last = format!("Y{y}\nX{x}\nY66.\n");
        for (at, sides) in [("X50. Y66.", SIDES), ("X47. Y63.", ARC)] {
            let r = plasma(at, &format!("{sides}{last}"));
            assert_eq!(rules(&r), ["cut-after-drop"], "{at} {last}: {:?}", r.issues);
        }
    }
    // The same on the other controls, in a plate of 20 by 15 mm.
    for (control, kerf, last) in [
        ("waterjet-iso", 1.0, "Y14.4\nX18.\nY20.\n"),
        ("grbl-laser", 0.2, "Y14.82\nX13.\nY20.\n"),
    ] {
        let path = format!("Y15.\nX20.\nY0.\nX0.\n{last}");
        let r = read(control, kerf, "X10. Y20.", &path);
        assert_eq!(rules(&r), ["cut-after-drop"], "{control}: {:?}", r.issues);
    }
}

#[test]
fn a_last_side_that_slants_back_to_the_first_one_cuts_a_loose_part() {
    for (at, path) in [
        (
            "X50. Y66.",
            format!("{SIDES}Y58.6\nX50.\nX78. Y60.\nY66.\n"),
        ),
        ("X47. Y63.", format!("{ARC}Y58.6\nX50.\nX78. Y60.\nY66.\n")),
        (
            "X50. Y66.",
            format!("{SIDES}Y58.6\nX50.\nX60. Y60.\nY66.\n"),
        ),
        // Back to the end of a short first side.
        (
            "X50. Y66.",
            "Y60.\nX65.\nY55.\nX100.\nY0.\nX0.\nY58.6\nX50.\nX65. Y60.\nY66.\n".into(),
        ),
        // The same behind an arc.
        (
            "X47. Y63.",
            "G3 X50. Y60. I3. J0.\nG1 X65.\nY55.\nX100.\nY0.\nX0.\nY58.6\nX50.\nX65. Y60.\nY66.\n"
                .into(),
        ),
        // Behind a slanted lead-in, and nearly to the corner at the end of the first side.
        (
            "X31.465 Y48.758",
            "X42.024 Y43.332\nX71.407\nY0.\nX0.\nY42.885\nX42.024\nX69.407 Y43.332\nY49.832\n"
                .into(),
        ),
    ] {
        let r = plasma(at, &path);
        assert_eq!(rules(&r), ["cut-after-drop"], "{path}: {:?}", r.issues);
    }
    let path = "X-5.828 Y49.746\nX23.227 Y86.806\nX50.991 Y65.040\nX0. Y0.\nX-27.637 Y21.667\nX-5.702 Y49.647\nX-4.280 Y51.720\nX-8.372 Y54.928\n";
    let r = read("grbl-laser", 0.2, "X-11.248 Y47.609", path);
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
}

/// A circle of chords from X0 Y`r`, clockwise, whose last chords have the radius `last`: they go on
/// past the start to `over` chords after it.
fn round(r: f64, last: f64, chords: usize, over: usize) -> String {
    let at = |i: usize, r: f64| {
        let a = std::f64::consts::TAU * i as f64 / chords as f64;
        format!("X{:.3} Y{:.3}\n", r * a.sin(), r * a.cos())
    };
    let first = (0..=chords - 4).map(|i| at(i, r));
    first
        .chain((chords - 4..=chords + over).map(|i| at(i, last)))
        .collect()
}

#[test]
fn a_low_last_side_that_never_meets_the_first_one_cuts_a_loose_part() {
    // It rises slowly and ends between half a kerf and a kerf from the first side. The lead-out
    // then crosses that side.
    for last in [
        "Y58.9\nX75. Y59.2\n",
        "Y58.6\nX75. Y59.2\n",
        "Y58.7\nX75. Y59.\n",
        "Y58.6\nX78. Y59.2\n",
        "Y58.9\nX75. Y59.3\n",
        "Y58.9\nX85. Y59.2\n",
    ] {
        for (at, sides) in [("X50. Y66.", SIDES), ("X47. Y63.", ARC)] {
            let r = plasma(at, &format!("{sides}{last}Y66.\n"));
            assert_eq!(rules(&r), ["cut-after-drop"], "{at} {last}: {:?}", r.issues);
        }
    }
    for (control, kerf, last) in [
        ("waterjet-iso", 1.0, "Y14.2\nX18. Y14.4\nY20.\n"),
        ("grbl-laser", 0.2, "Y14.8\nX13. Y14.88\nY20.\n"),
    ] {
        let path = format!("Y15.\nX20.\nY0.\nX0.\n{last}");
        let r = read(control, kerf, "X10. Y20.", &path);
        assert_eq!(rules(&r), ["cut-after-drop"], "{control}: {:?}", r.issues);
    }
    // A circle whose last chords have a radius that is too small, behind a steep lead-in and
    // behind an arc that turns into the circle with no corner. The lead-out is steep or flat.
    let arc = "G3 X0. Y10. I3. J0.\nG1\n";
    for low in [0.06, 0.12, 0.14, 0.17] {
        for (at, lead) in [("X0. Y12.", ""), ("X-3. Y13.", arc)] {
            for out in ["X5. Y13.\n", "X9. Y11.\n"] {
                let path = format!("{lead}{}{out}", round(10.0, 10.0 - low, 60, 3));
                let r = read("grbl-laser", 0.2, at, &path);
                assert_eq!(rules(&r), ["cut-after-drop"], "{low} {at} {out}");
            }
        }
    }
}

#[test]
fn a_flat_lead_in_does_not_hide_a_last_side_that_cuts_a_loose_part() {
    // The first side is as good as a part of the lead-in: 10 to 28 degrees, and with no corner at
    // the end of that side. The last side starts at Y58.6 and slants back, or slants all the way.
    let low = "Y58.6\nX50.\nX65. Y60.\nY66.\n";
    let slant = "Y54.5\nX65. Y60.\nY66.\n";
    for deg in [10.0_f64, 16.0, 20.0, 25.0, 28.0, 35.0] {
        let a = deg.to_radians();
        for long in [6.0, 10.0] {
            let at = format!(
                "X{:.3} Y{:.3}",
                50.0 - long * a.cos(),
                60.0 + long * a.sin()
            );
            for step in ["Y55.\n", ""] {
                for last in [low, slant] {
                    let path = format!("X50. Y60.\nX65.\n{step}X100.\nY0.\nX0.\n{last}");
                    let r = plasma(&at, &path);
                    let got = rules(&r);
                    assert!(
                        got.contains(&"cut-after-drop"),
                        "{deg} {long} {path}: {got:?}"
                    );
                    assert!(!r.pass);
                }
            }
        }
    }
    let r = read(
        "waterjet-iso",
        1.0,
        "X4.362 Y17.052",
        "X10. Y15.\nX15.\nY11.\nX30.\nY0.\nX-10.\nY14.1\nX10.\nX15. Y15.\nY20.\n",
    );
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    // With M4 and no lead-in there is no corner at all.
    let path = "X13.\nY12.\nX20.\nY0.\nX0.\nY14.8\nX10.\nX13. Y15.\n";
    let r = read("grbl-laser", 0.2, "X10. Y15.", path);
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
}

#[test]
fn a_cut_that_goes_on_from_its_own_corner_into_the_part_is_an_error() {
    // From the bottom of a notch round the plate, and then into the loose part and back.
    let notch = "X13. Y15.\nX20.\nY0.\nX0.\nY15.\nX7.\nX10. Y10.\n";
    let r = read("grbl-laser", 0.2, "X10. Y10.", notch);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let r = read(
        "grbl-laser",
        0.2,
        "X10. Y10.",
        &format!("{notch}Y6.\nY10.\n"),
    );
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
}

#[test]
fn a_right_contour_with_a_steep_lead_in_gives_no_message() {
    // An arc of two kerfs is steep enough.
    let r = plasma("X47. Y63.", &format!("{ARC}Y60.\nX50.\nY66.\n"));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    // Also with a last side that goes on 5 mm over the start.
    for last in ["Y60.\nX50.\nY66.\n", "Y60.\nX55.\nY66.\n"] {
        for (control, kerf) in [
            ("tormach-plasma", 1.5),
            ("waterjet-iso", 1.0),
            ("grbl-laser", 0.2),
        ] {
            let r = read(control, kerf, "X50. Y66.", &format!("{SIDES}{last}"));
            assert_eq!(rules(&r), NONE, "{control} {last}: {:?}", r.issues);
            assert_eq!(of(&r, Kind::Part).len(), 1);
        }
    }
}

#[test]
fn a_right_contour_with_a_flat_lead_in_is_refused_not_guessed() {
    // The known limit: its last side meets the kerf of the lead-in before its end, and that looks
    // like a last side that cuts a loose part. The error says what to do.
    let two = "G3 X10. Y15. I3. J0.\nG1 X20.\nY0.\nX0.\nY15.\nX10.\nY18.\nX37.\nG3 X40. Y15. I3. J0.\nG1 X50.\nY0.\nX30.\nY15.\nX40.\nY18.\n";
    for (at, path) in [
        ("X47. Y63.", format!("{ARC}Y60.\nX50.\nY66.\n")),
        ("X7. Y18.", two.into()),
    ] {
        let r = read("grbl-laser", 0.2, at, &path);
        assert_eq!(rules(&r), ["cut-after-drop"], "{path}: {:?}", r.issues);
        assert!(r.issues[0].text.contains("steeper lead-in"));
    }
}

#[test]
fn a_contour_that_closes_has_no_leads_that_cross() {
    // A comb whose notches are as wide as the tab: with a point at the start of the contour, with
    // the lead-in on the line of the first side, and with a notch just above the start.
    let comb = "X30.\nY20.\nX27.\nY4.\nX24.\nY20.\nX21.\nY4.\nX18.\nY20.\nX0.\n";
    let mut cfg = on("waterjet-iso", 1.0);
    cfg.process.tabs = Some(3.0);
    let go = |at: &str, path: &str| {
        let text = format!(
            "G21 G90 G17 G40\nG0 {at}\nM10\nG4 P0.3\nM12\nG4 P0.8\nG1 F300.\n{path}M13\nM11\nM30\n"
        );
        run(&text, "comb.nc", &cfg).unwrap().report
    };
    for (at, path) in [
        ("X-4. Y0.", format!("X0.\n{comb}Y0.\nY-4.\n")),
        ("X-4. Y0.", format!("{comb}Y-4.\n")),
        ("X21. Y-4.", format!("Y0.\n{comb}Y0.\nX21.\nY-4.\n")),
    ] {
        let r = go(at, &path);
        assert_eq!(rules(&r), NONE, "{path}: {:?}", r.issues);
        assert!((of(&r, Kind::Part)[0].area_mm2 - 423.2).abs() < 0.5);
    }
    // Leads from one point in front of a gap, and leads that cross far from it.
    let round = "Y15.\nX20.\nY0.\nX0.\nY15.\nX7.\n";
    for (at, path) in [
        ("X8.5 Y20.", format!("X10. {round}X8.5 Y20.\n")),
        ("X10. Y45.", format!("{round}X11. Y50.\n")),
    ] {
        let r = go(at, &path);
        assert_eq!(rules(&r), ["leads-cross"], "{path}: {:?}", r.issues);
    }
}

/// A plate of 20 by 15 mm from the point above the middle of its upper side, in G91.
const PLATE: &str = "G91\nG1 Y-3. F1000.\nX10.\nY-15.\nX-20.\nY15.\nX10.\nY3.\nG90\n";

fn laser(body: &str, tabs: Option<f64>) -> Report {
    let mut cfg = on("grbl-laser", 0.2);
    cfg.process.tabs = tabs;
    let text = format!("G21 G90 G17 G40\n{body}M30\n");
    run(&text, "travel.nc", &cfg).unwrap().report
}

#[test]
fn a_slow_way_to_the_next_contour_is_a_warning() {
    let held = PLATE.replace("X10.\nY3.\n", "X9.\n");
    for (body, ways, tabs) in [
        // There and back.
        (
            format!("G0 X0. Y0.\nM5\nG1 X10. Y18. F3000.\nM4 S800\n{PLATE}M5\nG1 X0. Y0.\n"),
            2,
            None,
        ),
        (
            format!("G0 X0. Y0.\nG1 X10. F3000.\nY18.\nM4 S800\n{PLATE}M5\n"),
            1,
            None,
        ),
        (
            format!("G0 X10. Y18.\nM4 S800\n{PLATE}M5\nG1 X40. F3000.\nM4\n{PLATE}M5\n"),
            1,
            None,
        ),
        // A contour that a tab holds is whole too.
        (
            format!("G0 X10. Y18.\nM4 S800\n{held}M5\nG1 X0. Y30.\n"),
            1,
            Some(1.0),
        ),
    ] {
        let r = laser(&body, tabs);
        let want = vec!["feed-with-head-off"; ways];
        assert_eq!(rules(&r), want, "{body}: {:?}", r.issues);
        assert!(r.pass);
    }
}

#[test]
fn a_cut_with_the_beam_forgotten_stays_an_error() {
    let next = "G1 X40. F3000.\n";
    for body in [
        // The second of three contours, with G1 all the way.
        format!("G0 X10. Y18.\nM4 S800\n{PLATE}M5\n{next}{PLATE}G1 X70.\nM4\n{PLATE}M5\n"),
        // The last side, the first side, a slot between two rapids, and a full circle.
        format!(
            "G0 X10. Y18.\nM4 S800\n{}M5\n",
            PLATE.replace("X10.\nY3.\n", "M5\nX10.\n")
        ),
        format!(
            "G0 X10. Y18.\nS800\n{}M5\n",
            PLATE.replace("X10.\nY-15.\n", "X10.\nM4\nY-15.\n")
        ),
        format!("G0 X10. Y8.\nM5 S800\nG1 X12. F900.\nG0 X10. Y18.\nM4\n{PLATE}M5\n"),
        format!("G0 X10. Y18.\nM4 S800\n{PLATE}M5\nG2 X10. Y18. I0. J3.\n"),
    ] {
        let r = laser(&body, None);
        assert!(!r.pass, "{body}: {:?}", r.issues);
        assert!(rules(&r).contains(&"feed-with-head-off"), "{body}");
    }
    // The other controls keep the error.
    let text = format!(
        "G21 G90 G17 G40\nF2000.\nG0 X50. Y66.\nG15\nG16\nG1\n{SIDES}Y60.\nX50.\nY66.\nM205\nG1 X60.\nG30\nM30\n"
    );
    let r = run(&text, "t.nc", &on("tormach-plasma", 1.5)).unwrap();
    assert_eq!(rules(&r.report), ["feed-with-head-off"]);
    assert!(!r.report.pass);
}

#[test]
fn a_dwell_of_no_length_says_nothing() {
    for (m, p, want) in [
        ("M3", "P0", None),
        ("M4", "P0", None),
        ("M3", "P0.4", Some("dwell-with-beam-off")),
    ] {
        let r = laser(
            &format!("G0 X10. Y18.\n{m} S800\nG4 {p}\n{PLATE}M5\n"),
            None,
        );
        assert_eq!(rules(&r), Vec::from_iter(want), "{m} {p}: {:?}", r.issues);
    }
}
