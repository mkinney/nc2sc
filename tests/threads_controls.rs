//! Threads (#16) together with cutter compensation (#1), Mazak (#7) and Grbl (#3).
//! Provenance: our own programs; the thread sizes are the public ISO metric ones.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, tools};

const TABLE: &str = "0 threadmill 6 pitch=1.5\n1 flat 6\n4 drill 5 angle=118\n6 threadmill 6 pitch=1.5\n8 tap 6 pitch=1\n";

fn run(control: &str, text: &str) -> Outcome {
    let c = Config {
        tools: tools::parse_table(TABLE).unwrap(),
        ..config(control)
    };
    gcode_sim::run(text, "threads.nc", None, &c).unwrap()
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// A hole of 8.5 mm, then T6 along the major diameter of M10x1.5 with G41. `spindle` is line 11,
/// and `last` comes between the last arc (line 16) and G40.
fn compensated(spindle: &str, last: &str) -> String {
    format!(
        "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-8 F200\nG1 X1.25\nG3 I-1.25\nG1 X0\nG0 Z5\nT6 M6\n{spindle}\nG0 X0 Y0\nG1 Z-6 F300\nG41 D6 G1 X5\nG3 Z-4.5 I-5\nG3 Z-3 I-5\n{last}\nG40\nG1 X-1\nG0 Z5\nM30\n"
    )
}

#[test]
fn a_thread_mill_is_checked_on_its_compensated_path() {
    let o = run("linuxcnc", &compensated("S3000 M3", ""));
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert_eq!(o.report.run.threads_count, 1);
    let t = &o.report.run.threads[0];
    assert_eq!((t.line, t.tool), (15, Some(6)));
    assert!((t.pitch_mm.unwrap() - 1.5).abs() < 1e-9);
    assert!((t.diameter_mm.unwrap() - 10.0).abs() < 1e-9);
    // The pitch is checked there too.
    let wrong = compensated("S3000 M3", "").replace("Z-3 I-5", "Z-3.5 I-5");
    assert_eq!(errors(&run("linuxcnc", &wrong)), [("thread-pitch", 16)]);
}

#[test]
fn a_compensated_move_keeps_the_spindle_state_of_its_own_block() {
    // M3 comes after the last arc, which is cut only when the G40 is read.
    let stopped = |last: &str| {
        let o = run("linuxcnc", &compensated("S3000", last));
        o.report.run.cut_with_spindle_off
    };
    // Only the lead-out, which leaves the metal, is after it.
    assert!(stopped("M3") > 0);
    assert_eq!(stopped("M3") + 1, stopped(""));
}

#[test]
fn g33_1_while_compensation_is_on_is_an_error() {
    let p = compensated("S3000 M3", "G33.1 Z-7 K1.5");
    assert!(errors(&run("linuxcnc", &p)).contains(&("cutter-comp", 17)));
}

#[test]
fn on_mazak_the_pitch_is_known_only_in_g95() {
    let p = |tap: &str| {
        format!(
            "G21 G90 G17 G94\nT4 M6\nS2000 M3\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-9. R1. F100.\nG80\nT8 M6\nS500 M3\nG0 X0. Y0. Z5.\n{tap}\nG80\nG0 Z5.\nM30\n"
        )
    };
    let o = run("mazak", &p("G95 G84 X0. Y0. Z-6. R1. F1."));
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert_eq!(o.report.run.threads_count, 1);
    // F500 is the feed or the pitch, by H and a parameter.
    let o = run("mazak", &p("G84 X0. Y0. Z-6. R1. F500."));
    assert_eq!(errors(&o), [("thread-pitch", 10)]);
}

#[test]
fn on_grbl_a_helix_before_the_first_t_has_the_tool_of_the_program() {
    let p = "G21 G90 G17\nS3000 M3\nG0 X0 Y0 Z5\nG1 Z-6 F300\nG1 X2\nG3 X2 Z-4.5 I-2\nG1 X0\nG0 Z5\nM30\n";
    let o = run("grbl", p);
    assert_eq!(o.report.run.threads_count, 1, "{:?}", o.report.issues);
    assert_eq!(o.report.run.threads[0].tool, Some(0));
}
