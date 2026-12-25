//! Behind a flat lead-in, a side of the contour that slants or has a step stays an error, as in 0.2.0,
//! and a right contour passes (#183). Provenance: our own programs; the first ones are from the issue and
//! from the comments on #184.

mod common;

use common::*;
use gcode_sim::issue::Severity;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

fn read(control: &str, kerf: f64, offset_path: bool, body: &str) -> Report {
    let cfg = Config {
        control: control.into(),
        kerf: Some(kerf),
        sheet: None,
        resolution: None,
        offset_path,
        ..config()
    };
    let text = format!("G21 G90 G94 G17 G40\n{body}M30\n");
    run(&text, "sides.nc", &cfg).unwrap().report
}

/// A kerf of 1 mm. The contour starts at X60 Y70 behind a flat arc, a flat line, or an arc after a line.
fn plates(sides: &str) -> Vec<Report> {
    let leads = [
        ("X50. Y80.", "G3 X60. Y70. I10. J0.\nG1 "),
        ("X42. Y75.", "G1 X60. Y70.\n"),
        ("X50. Y84.", "G1 Y80.\nG3 X60. Y70. I10. J0.\nG1 "),
    ];
    let each = leads.map(|(at, lead)| {
        let body = format!("G0 {at}\nM4 S800\nG1 F1000.\n{lead}{sides}Y80.\nM5\n");
        read("grbl-laser", 1.0, true, &body)
    });
    each.into()
}

fn refused(sides: &str) {
    for r in plates(sides) {
        assert!(!r.pass, "{sides}: {:?}", r.issues);
        assert_eq!(rules(&r), ["cut-after-drop"], "{sides}: {:?}", r.issues);
    }
}

fn passes(sides: &str) {
    for r in plates(sides) {
        assert_eq!(rules(&r), NONE, "{sides}: {:?}", r.issues);
        let mut notes = r.issues.iter().filter(|i| i.severity == Severity::Note);
        assert!(notes.any(|i| i.rule == "flat-lead-in"), "{sides}");
        assert_eq!(of(&r, Kind::Part).len(), 1, "{sides}");
    }
}

#[test]
fn the_programs_of_the_issue_and_of_the_comments_are_errors() {
    let slant = "G0 X7. Y18.\nM4 S800\nG1 F1000.\nG3 X10. Y15. I3. J0.\nG1 X20.\nY0.\nX0.\nY14.92\nX10. Y15.\nY18.\nM5\n";
    let low = "G0 X56.296 Y109.223\nM4 S800\nG1 F1000.\nG3 X83.243 Y82.276 I26.946 J0.\nG1\nX140.779\nY0.\nX0.\nY81.276\nX44.398 Y82.276\nX83.243\nY88.276\nM5\n";
    for (kerf, body) in [(0.2, slant), (1.0, low)] {
        let r = read("grbl-laser", kerf, true, body);
        assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    }
    // A step of exactly 1.5 kerfs, 49 kerfs before the start.
    for y in ["38.5", "38.6"] {
        let body = format!(
            "G0 X50. Y50.\nG15\nG16\nG1 F1000.\nG3 X60. Y40. I10. J0.\nG1 X100.\nY0.\nX0.\nY{y}\nX10.\nX11. Y40.\nX60.\nM205\n"
        );
        let r = read("tormach-plasma", 1.0, true, &body);
        assert_eq!(rules(&r), ["cut-after-drop"], "{y}: {:?}", r.issues);
    }
}

#[test]
fn a_side_that_slants_to_the_start_is_an_error() {
    // Steeper than the lead-in, or a little too high up to the start: 0.2.0 passes some of these.
    for y in ["69.95", "69.9", "69.5", "69.", "68.6", "67.", "73."] {
        // From the corner, from a place far back on the side, and the first side.
        refused(&format!("X120.\nY0.\nX0.\nY{y}\nX60. Y70.\n"));
        refused(&format!("X120.\nY0.\nX0.\nY{y}\nX35. Y70.\nX60.\n"));
        refused(&format!("X120. Y{y}\nY0.\nX0.\nY70.\nX60.\n"));
        // It comes up near its corner, and the program has a short move at the start.
        refused(&format!("X120.\nY0.\nX0.\nY{y}\nX4. Y70.\nX60.\n"));
        refused(&format!("X120.\nY0.\nX0.\nY{y}\nX59.8 Y70.\nX60.\n"));
    }
}

#[test]
fn a_step_in_a_side_is_an_error_up_to_five_kerfs() {
    for low in [0.3, 1.0, 1.5, 2.0, 3.0, 4.0, 4.9] {
        let y = 70.0 - low;
        // Square, in a slant, in two moves, and with a round corner.
        for step in [
            "X35.\nY70.\n".to_string(),
            "X33.\nX35. Y70.\n".to_string(),
            format!("X33.\nX34. Y{:.3}\nX35. Y70.\n", 70.0 - low / 2.0),
            format!("X{:.3}\nG3 X35. Y70. I0. J{low}\nG1 ", 35.0 - low),
        ] {
            refused(&format!("X120.\nY0.\nX0.\nY{y}\n{step}X60.\n"));
        }
        // Too high, in the first side, and in a side that does not meet the start.
        refused(&format!(
            "X120.\nY0.\nX0.\nY{}\nX35.\nY70.\nX60.\n",
            70.0 + low
        ));
        refused(&format!("X90.\nY{y}\nX120.\nY0.\nX0.\nY70.\nX60.\n"));
        refused(&format!("X120.\nY0.\nX60.\nY{low}\nX0.\nY70.\nX60.\n"));
    }
}

#[test]
fn right_contours_with_a_flat_lead_in_pass() {
    for sides in [
        "X120.\nY0.\nX0.\nY70.\nX60.\n",
        // A side in two moves, and one in many short ones.
        "X120.\nY0.\nX0.\nY70.\nX30.\nX60.\n",
        "X120.\nY0.\nX0.\nY70.\nX58.\nX58.5\nX59.\nX59.6\nX60.\n",
        // A real step, a real chamfer and a real notch.
        "X120.\nY0.\nX0.\nY60.\nX30.\nY70.\nX60.\n",
        "X120.\nY0.\nX0.\nY62.\nX8. Y70.\nX60.\n",
        "X90.\nY55.\nX100.\nY70.\nX120.\nY0.\nX0.\nY70.\nX60.\n",
        // Round corners, and round ends.
        "X110.\nG2 X120. Y60. I0. J-10.\nG1 Y0.\nX0.\nY60.\nG2 X10. Y70. I10. J0.\nG1 X60.\n",
        "X90.\nG2 X90. Y0. I0. J-35.\nG1 X30.\nG2 X30. Y70. I0. J35.\nG1 X60.\n",
    ] {
        passes(sides);
    }
    // What the rule costs: a small chamfer can be a slip as well, so it is refused, as in 0.2.0.
    refused("X120.\nY0.\nX0.\nY68.\nX2. Y70.\nX60.\n");
}

#[test]
fn rounded_numbers_are_no_slant() {
    for deg in [7.0_f64, 33.3, 58.1, 121.7] {
        let (s, c) = deg.to_radians().sin_cos();
        let p = |x: f64, y: f64| format!("X{:.3} Y{:.3}", x * c - y * s, x * s + y * c);
        let body = format!(
            "G0 {}\nM4 S800\nG1 F1000.\nG3 {} I{:.3} J{:.3}\nG1 {}\n{}\n{}\n{}\n{}\n{}\nM5\n",
            p(50.0, 80.0),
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
        let r = read("grbl-laser", 1.0, true, &body);
        assert_eq!(rules(&r), NONE, "{deg}: {:?}", r.issues);
    }
}

/// With G41 the kerf's middle goes round each outside corner in an arc, also round a very flat one.
#[test]
fn a_slant_in_a_program_with_a_kerf_offset_is_an_error() {
    let go = |right: &str, left: &str, sides: &str| {
        let body = format!(
            "G0 X40. Y85.\nG15\nG16\nG1 F1000.\nG41.1 D1.\nG1 X50. Y80.\nG3 X60. Y70. I10. J0.\nG1 X120. Y{right}\nY0.\n{sides}X0.\nY{left}\nX60. Y70.\nG3 X70. Y80. I0. J10.\nG1 G40 X74. Y86.\nM205\n"
        );
        read("tormach-plasma", 1.0, false, &body)
    };
    let r = go("70.", "70.", "");
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    // A deep notch in the lower side is no step.
    let r = go("70.", "70.", "X70.\nY20.\nX50.\nY0.\n");
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    // The contour closes in the arc round a very flat corner.
    for (y, right) in [("135.", true), ("128.1", false)] {
        let body = format!(
            "G0 X-13. Y202.5\nG15\nG16\nG1 F1000.\nG41.1 D1.5\nG1 Y198.\nG3 X50. Y135. I63. J0.\nG1 X184.\nY0.\nX0.\nY{y}\nX50. Y135.\nG3 X62. Y147. I0. J12.\nG1 G40 X64. Y153.\nM205\n"
        );
        let r = read("tormach-plasma", 1.5, false, &body);
        assert_eq!(rules(&r).is_empty(), right, "{y}: {:?}", r.issues);
    }
    for y in ["69.9", "69.5", "68.", "66.", "72."] {
        for (right, left) in [(y, "70."), ("70.", y)] {
            let r = go(right, left, "");
            assert_eq!(
                rules(&r),
                ["cut-after-drop"],
                "{right} {left}: {:?}",
                r.issues
            );
        }
    }
}

/// The last side meets the first one at 2.5 degrees, and the contour closes in the first chord of the
/// arc that leads out.
#[test]
fn a_slant_that_ends_in_the_arc_of_the_lead_out_is_an_error() {
    let go = |from: &str, last: &str, out: &str| {
        let body = format!(
            "G0 {from}\nG15\nG16\nG1 F1000.\nG42.1 D1.5\nG1 X38.159 Y119.03\nX-3.951 Y192.42\nX-80.954 Y152.584\nX-7.635 Y10.857\n{last}\nX38.159 Y119.03\nG2 {out}\nM205\n"
        );
        read("tormach-plasma", 1.5, false, &body)
    };
    let out = "X42.668 Y133.205 I9.342 J4.833\nG1 G40 X46.963 Y137.96";
    let r = go("X63.56 Y80.74", "X72.637 Y52.384", out);
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    // The same with the last side on the line of the first one, and both leads turned with it.
    let out = "X42.047 Y133.388 I9.123 J5.235\nG1 G40 X46.132 Y138.325";
    let r = go("X65.2 Y81.88", "X72.637 Y58.941", out);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}
