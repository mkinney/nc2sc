//! Thread mills (#16): a helix in a hole or around a boss, its pitch, and the metal that the mill
//! may meet. Provenance: our own programs; the thread sizes are the public ISO metric ones.

mod common;

use common::{config, h};
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, tools};

/// T1 bores the hole, T6 is a 6 mm thread mill of 1.5 mm pitch: M10x1.5 is a helix of radius 2 in
/// a hole of 8.5 mm.
const TABLE: &str = "1 flat 6\n5 flat 10\n6 threadmill 6 pitch=1.5\n";

fn run(text: &str) -> Outcome {
    let c = Config {
        tools: tools::parse_table(TABLE).unwrap(),
        ..config("linuxcnc")
    };
    gcode_sim::run(text, "mill.nc", None, &c).unwrap()
}

/// A hole of 6 + 2 `r` mm to `z`, then the lines `mill` with T6.
fn bored(r: f64, z: f64, mill: &str) -> String {
    format!(
        "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z{z} F200\nG1 X{r}\nG3 I-{r}\nG1 X0\nG0 Z5\nT6 M6\nS3000 M3\nG0 X0 Y0 Z5\n{mill}\nG0 Z5\nM30\n"
    )
}

/// Three turns up from Z-6, in and out along X.
const HELIX: &str = "G1 Z-6 F300\nG1 X2\nG3 X2 Y0 Z-4.5 I-2\nG3 X2 Y0 Z-3 I-2\nG3 X-2 Y0 Z-2.25 I-2\nG3 X2 Y0 Z-1.5 I2\nG1 X0";

fn errors(o: &Outcome) -> Vec<&'static str> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect()
}

#[test]
fn a_thread_milled_hole_is_one_thread_and_passes() {
    let o = run(&bored(1.25, -8.0, HELIX));
    assert!(o.report.pass, "{:?}", o.report.issues);
    let r = &o.report.run;
    assert_eq!(r.threads_count, 1);
    let t = &r.threads[0];
    assert_eq!((t.code, t.line, t.tool), ("helix", 15, Some(6)));
    assert!(t.x_mm.abs() < 1e-9 && t.y_mm.abs() < 1e-9);
    assert_eq!(t.bottom_z_mm, -6.0);
    assert!((t.pitch_mm.unwrap() - 1.5).abs() < 1e-9);
    assert!((t.diameter_mm.unwrap() - 10.0).abs() < 1e-9);
    assert!((t.depth_mm.unwrap() - 6.0).abs() < 1e-9);
    // The hole keeps its 8.5 mm: the metal of the thread is not removed.
    assert_eq!(h(&o.dexel, 4.45, 0.05), 0.0);
    assert!(o.report.issues.iter().any(|i| i.rule == "thread-not-shown"));
}

#[test]
fn a_hole_too_small_too_shallow_or_missing_is_an_error() {
    for (r, z) in [(0.5, -8.0), (1.25, -4.0)] {
        let o = run(&bored(r, z, HELIX));
        // One for each line, not for each chord of an arc.
        let found = errors(&o).iter().filter(|r| **r == "thread-hole").count();
        assert!((1..=6).contains(&found), "{r} {z}: {found}");
        assert!(!o.report.pass);
    }
    let moved = HELIX.replace("G1 Z-6", "G0 X12\nG1 Z-6");
    assert!(errors(&run(&bored(1.25, -8.0, &moved))).contains(&"thread-hole"));
}

#[test]
fn a_hole_too_large_is_an_error() {
    assert_eq!(errors(&run(&bored(2.5, -8.0, HELIX))), ["thread-no-metal"]);
}

#[test]
fn the_helix_must_have_the_pitch_of_the_mill() {
    let o = run(&bored(1.25, -8.0, "G1 Z-6 F300\nG1 X2\nG3 Z-5 I-2\nG1 X0"));
    assert_eq!(errors(&o), ["thread-pitch"]);
    // Less than a full turn is no thread that can be checked.
    let half = "G1 Z-6 F300\nG1 X2\nG3 X-2 Z-5.25 I-2\nG1 X0";
    assert_eq!(errors(&run(&bored(1.25, -8.0, half))), ["thread-pitch"]);
}

#[test]
fn a_rapid_into_the_thread_is_an_error() {
    let rapid = HELIX.replace("G1 X2", "G0 X2");
    assert_eq!(
        errors(&run(&bored(1.25, -8.0, &rapid))),
        ["rapid-into-stock"]
    );
}

#[test]
fn a_thread_around_a_boss_has_no_major_diameter() {
    // T5 leaves a boss of 10 mm; T6 goes round it at radius 7.25, two turns up.
    let p = "G21 G90 G17\nT5 M6\nS5000 M3\nG0 X26 Y0 Z5\nG1 Z-6 F200\nG1 X10\nG2 I-10\nG0 Z5\nT6 M6\nS3000 M3\nG0 X14 Y0 Z5\nG0 Z-5\nG1 X7.25 F300\nG2 Z-3.5 I-7.25\nG2 Z-2 I-7.25\nG1 X12\nG0 Z5\nM30\n";
    let o = run(p);
    assert!(o.report.pass, "{:?}", o.report.issues);
    let t = &o.report.run.threads[0];
    assert_eq!((o.report.run.threads_count, t.diameter_mm), (1, None));
}

#[test]
fn the_helix_of_another_tool_is_no_thread() {
    let o = run(&bored(
        1.25,
        -8.0,
        "G0 Z5\nT1 M6\nM3\nG0 Z0\nG1 X1.25 F200\nG3 Z-1 I-1.25\nG1 X0",
    ));
    assert_eq!(o.report.run.threads_count, 0);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
}
