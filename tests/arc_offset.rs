//! An arc that starts at a number of another work offset (#141), with no travel given. The programs
//! are made up for the tests.

mod common;

use common::config;
use gcode_sim::issue::Severity;

/// The findings about an arc, as (rule, severity, line). No other error is expected.
fn found(control: &str, text: &str) -> Vec<(&'static str, Severity, usize)> {
    let mut cfg = config(control);
    cfg.resolution = 0.4;
    let o = gcode_sim::run(text, "t.nc", None, &cfg).unwrap();
    let all = o.report.issues.iter();
    let arcs = all.filter(|i| i.severity == Severity::Error || i.rule.starts_with("arc"));
    arcs.map(|i| (i.rule, i.severity, i.line)).collect()
}

fn error(line: usize) -> Vec<(&'static str, Severity, usize)> {
    vec![("arc", Severity::Error, line)]
}

fn warning(line: usize) -> Vec<(&'static str, Severity, usize)> {
    vec![("arc-work-offset", Severity::Warning, line)]
}

const SHARED: [&str; 9] = [
    "fanuc", "haas", "linuxcnc", "tormach", "centroid", "mazak", "mach3", "mach4", "grblhal",
];

/// `body` from line 5 on, at X10 Y0 Z-1 of G54.
fn program(control: &str, body: &str) -> String {
    let modes = match control {
        "mach3" | "mach4" => "G21 G90 G17 G91.1",
        _ => "G21 G90 G17",
    };
    format!("{modes}\nT1 M6\nS1000 M3\nG54 G0 X10. Y0. Z5.\nG1 Z-1. F100.\n{body}\nM30\n")
}

#[test]
fn an_arc_from_a_position_of_another_work_offset_is_an_error() {
    for control in SHARED {
        for body in [
            "G55 G3 X-10. Y0. I-10. J0. F100.",
            "G55\nG3 X-10. Y0. I-10. J0. F100.",
            "G55 G3 X-10. Y0. R10. F100.",
            // Only one of the two axes was moved in G55.
            "G55\nG1 X10.\nG3 X-10. Y0. I-10. J0. F100.",
            "G55\nG1 Y0.\nG3 X-10. Y0. I-10. J0. F100.",
        ] {
            let line = 5 + body.lines().count();
            let text = program(control, body);
            assert_eq!(found(control, &text), error(line), "{control}: {body}");
        }
    }
    let grbl = "G21 G90 G17\nT1 S1000 M3\nG54 G0 X10 Y0 Z5\nG55 G3 X-10 Y0 I-10 J0 F100\nM30\n";
    assert_eq!(found("grbl", grbl), error(4));
}

#[test]
fn an_arc_with_a_known_shape_stays_accepted() {
    for control in SHARED {
        for body in [
            // Both axes are moved in the new work offset.
            "G55 G1 X10. Y0.\nG3 X-10. Y0. I-10. J0. F100.",
            "G55\nG1 X10.\nY0.\nG3 X-10. Y0. I-10. J0. F100.",
            // The same work offset again.
            "G54 G3 X-10. Y0. I-10. J0. F100.",
            "G55\nG54 G3 X-10. Y0. I-10. J0. F100.",
            // Everything counts from the start: a full circle, and G91.
            "G55 G3 I-10. J0. F100.",
            "G55 G91 G3 X-20. Y0. I-10. J0. F100.",
            // Y is not named, so it stays where it is.
            "G55 G1 X10.\nG3 X-10. I-10. J0. F100.",
        ] {
            // As in one work offset. Mach4 refuses an arc that does not name both axes there too.
            let one = found(control, &program(control, &body.replace("G55", "G54")));
            assert!(one.is_empty() || control == "mach4", "{control}: {body}");
            let text = program(control, body);
            assert_eq!(found(control, &text), one, "{control}: {body}");
        }
    }
}

#[test]
fn a_helix_from_a_z_of_another_work_offset_is_a_warning() {
    let body = "G55 G1 X10. Y0.\nG3 X-10. Y0. Z-2. I-10. J0. F100.\nX10. Y0. Z-1. I10. J0.";
    for control in SHARED {
        assert_eq!(found(control, &program(control, body)), warning(7));
    }
    // In G18 the Z is an axis of the arc itself.
    let body = "G18\nG55 G1 X10. Y0.\nG3 X-10. Z-1. I-10. K0. F100.";
    assert_eq!(found("fanuc", &program("fanuc", body)), error(8));
}

#[test]
fn an_absolute_centre_counts_as_a_number_of_the_new_work_offset() {
    let text = |body: &str| program("linuxcnc", &format!("G90.1\nG55\n{body}"));
    let full = "G3 I0. J0. F100.";
    assert_eq!(found("linuxcnc", &text(full)), error(8));
    let moved = format!("G1 X10. Y0.\n{full}");
    assert_eq!(found("linuxcnc", &text(&moved)), []);
}

#[test]
fn polar_coordinates_take_both_axes() {
    // The block names the angle only, but both X and Y of its end come from the zero of G55.
    let polar = "G16\nG1 X10. Y0.\nG55 G3 Y90. R10. F100.";
    assert_eq!(found("fanuc", &program("fanuc", polar)), error(8));
    let polar = "G16\nG55 G1 X10. Y0.\nG3 Y90. R10. F100.";
    assert_eq!(found("fanuc", &program("fanuc", polar)), []);
}

#[test]
fn okuma_and_sinumerik_have_the_same_check() {
    let okuma = |body: &str| {
        let head =
            "G21 G90 G17\nT1\nM6\nG15 H1\nS1000 M3\nG0 X10. Y0.\nG56 H1 Z5.\nG1 Z-1. F100.\n";
        found("okuma", &format!("{head}{body}\nM2\n"))
    };
    let arc = "G3 X-10. Y0. I-10. J0. F100.";
    assert_eq!(okuma(&format!("G15 H2\n{arc}")), error(10));
    assert_eq!(okuma(&format!("G16 H2 {arc}")), error(9));
    assert_eq!(okuma(&format!("G15 H2\nG1 X10. Y0.\n{arc}")), []);

    let siemens = |body: &str| {
        let head = "G71 G90 G17 G54\nT1 M6\nS1000 M3\nG0 X10 Y0 Z5\nG1 Z-1 F100\n";
        found("sinumerik", &format!("{head}{body}\nM30\n"))
    };
    for arc in [
        "G3 X-10 Y0 I-10 J0",
        "G3 X-10 Y0 CR=10",
        "G3 X=AC(-10) Y0 I-10 J0",
        "G3 I=AC(0) J=AC(0)",
    ] {
        assert_eq!(siemens(&format!("G55 {arc}")), error(6), "{arc}");
        assert_eq!(siemens(&format!("G505\n{arc}")), error(7), "{arc}");
        assert_eq!(siemens(&format!("G55 G1 X10 Y0\n{arc}")), [], "{arc}");
        assert_eq!(siemens(&format!("G54 {arc}")), [], "{arc}");
    }
    assert_eq!(siemens("G55 G3 X=IC(-20) Y=IC(0) I-10 J0"), []);
    let helix = "G55 G1 X10 Y0\nG3 X-10 Y0 Z-2 I-10 J0";
    assert_eq!(siemens(helix), warning(7));
}
