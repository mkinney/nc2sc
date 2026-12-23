//! Threads (#16) under a rotation, mirror or scaling (#11): each is checked and listed where the
//! control cuts it. Provenance: our own programs; the thread sizes are the public ISO metric ones.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, tools};

const TABLE: &str = "1 flat 6\n4 drill 5 angle=118\n6 threadmill 6 pitch=1.5\n8 tap 6 pitch=1\n";

fn run(control: &str, text: &str) -> Outcome {
    let c = Config {
        tools: tools::parse_table(TABLE).unwrap(),
        ..config(control)
    };
    gcode_sim::run(text, "threads.nc", None, &c).unwrap()
}

fn errors(o: &Outcome) -> Vec<&'static str> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect()
}

/// The place, the bottom and the pitch of each thread of a run that passes.
fn threads(o: &Outcome) -> Vec<[f64; 4]> {
    assert!(o.report.pass, "{:?}", o.report.issues);
    let list = o.report.run.threads.iter();
    list.map(|t| [t.x_mm, t.y_mm, t.bottom_z_mm, t.pitch_mm.unwrap()])
        .collect()
}

fn near(found: &[[f64; 4]], want: [f64; 4]) {
    assert_eq!(found.len(), 1);
    let same = found[0].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(same, "{found:?}, not {want:?}");
}

/// A hole of 5 mm at `drill`, then a tap of 6 mm at X8 Y0 under `on`.
fn tapped(drill: &str, on: &str, off: &str) -> String {
    format!(
        "G21 G90 G17 G94\nT4 M6\nS2000 M3\nG0 X0. Y0. Z5.\nG81 {drill} Z-12. R1. F100.\nG80\nT8 M6\nS500 M3\nG0 X0. Y0. Z5.\n{on}\nG0 X8. Y0. Z5.\nG84 X8. Y0. Z-6. R1. F500.\nG80\n{off}\nG0 X0. Y0. Z5.\nM30\n"
    )
}

/// A hole of 8.5 mm at Y8, then one turn of M10x1.5 at X8 Y0 under `on`; `z` is its rise.
fn milled(on: &str, off: &str, z: &str) -> String {
    format!(
        "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y8. Z5.\nG1 Z-9. F200.\nG1 X1.25\nG3 I-1.25\nG1 X0.\nG0 Z5.\nT6 M6\nS3000 M3\nG0 X0. Y0. Z5.\n{on}\nG0 X8. Y0. Z5.\nG1 Z-6. F300.\nG1 X10.\nG3 Z{z} I-2.\nG1 X8.\nG0 Z5.\n{off}\nG0 X0. Y0. Z5.\nM30\n"
    )
}

#[test]
fn a_tap_is_checked_where_the_transform_puts_it() {
    for control in ["fanuc", "haas"] {
        let turned = |drill: &str| run(control, &tapped(drill, "G68 X0. Y0. R90.", "G69"));
        near(&threads(&turned("X0. Y8.")), [0.0, 8.0, -6.0, 1.0]);
        // The hole is where the program says, and not where the control taps.
        assert_eq!(errors(&turned("X8. Y0.")), ["thread-hole"], "{control}");
    }
    let mirrored = tapped("X-8. Y0.", "G51.1 X0.", "G50.1 X0.");
    near(&threads(&run("fanuc", &mirrored)), [-8.0, 0.0, -6.0, 1.0]);
}

#[test]
fn a_milled_thread_is_checked_where_the_transform_puts_it() {
    let turned = |z: &str| run("fanuc", &milled("G68 X0. Y0. R90.", "G69", z));
    near(&threads(&turned("-4.5")), [0.0, 8.0, -6.0, 1.5]);
    assert_eq!(errors(&turned("-5.")), ["thread-pitch"]);
}

#[test]
fn scaling_changes_the_pitch_and_the_depth_of_a_thread() {
    // Z-6 to Z-4.5 becomes Z-7.2 to Z-5.4: a pitch of 1.8 mm with a mill of 1.5 mm.
    let on = "G51 X8. Y0. Z0. P1.2";
    let p = milled(on, "G50", "-4.5").replace("X0. Y8. Z5.", "X8. Y0. Z5.");
    let p = p.replace("G1 X1.25\nG3 I-1.25\nG1 X0.", "G1 X9.25\nG3 I-1.25\nG1 X8.");
    let o = run("fanuc", &p);
    assert!(
        errors(&o).contains(&"thread-pitch"),
        "{:?}",
        o.report.issues
    );
    let t = &o.report.run.threads[0];
    assert!((t.bottom_z_mm + 7.2).abs() < 1e-6, "{}", t.bottom_z_mm);
    assert!((t.pitch_mm.unwrap() - 1.8).abs() < 1e-6);
    // Haas scales the levels of a cycle: the tap goes to Z-12, below the hole of 5 mm to Z-9.
    let on = "G51 X8. Y0. Z0. P2.";
    let p = tapped("X8. Y0.", on, "G50").replace("Z-12.", "Z-9.");
    assert_eq!(errors(&run("haas", &p)), ["thread-hole"]);
}
