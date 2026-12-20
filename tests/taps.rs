//! Taps (#54): a tap in a hole that is already cut is a warning (the thread is not shown); a tap
//! into uncut metal (no hole, a hole too small for the tap drill, or a tap deeper than the hole)
//! is an error. Provenance: our own programs and checks.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::tools;

/// An M6x1 tap (tap drill 5 mm, D - P) 10 mm deep at X0 Y0, after `before`.
fn tap_after(before: &str) -> Outcome {
    let program = format!(
        "(T8 T8 M6x1 tap - TAP D6)
G21 G90 G17
{before}T8 M6
S300 M3
G0 X0 Y0 Z5
G84 X0 Y0 Z-10 R1 F300
G80
M30
"
    );
    let cfg = gcode_sim::Config {
        tools: tools::parse_table("units mm\n1 drill 5 angle=118\n2 drill 4 angle=118\n3 drill 4.9 angle=118\n4 drill 4.7 angle=118\n").unwrap(),
        ..config("linuxcnc")
    };
    gcode_sim::run(&program, "tap.nc", None, &cfg).unwrap()
}

/// A drill `tool` down to `z` at X0 Y0.
fn drill(tool: u32, z: f64) -> String {
    format!("T{tool} M6\nS2000 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z{z} R1 F100\nG80\n")
}

fn of(o: &Outcome, rule: &str) -> Vec<(Severity, String)> {
    let all = o.report.issues.iter().filter(|i| i.rule == rule);
    all.map(|i| (i.severity, i.text.clone())).collect()
}

#[test]
fn a_tap_in_a_drilled_hole_is_a_warning_that_the_thread_is_not_shown() {
    // The 5 mm drill 12 mm deep: at the tap drill's radius less a cell its cone is above Z-10.
    let o = tap_after(&drill(1, -12.0));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let warned = of(&o, "thread-not-shown");
    assert_eq!(warned.len(), 1);
    assert_eq!(warned[0].0, Severity::Warning);
    assert!(warned[0].1.starts_with("T8 taps 1 hole"), "{warned:?}");
    // The tap is read from its comment, and removes nothing: between the tap drill (5 mm) and its
    // major diameter (6 mm) the stock is uncut.
    assert!(o.report.run.tools[&8].contains("M6x1"));
    assert_eq!(common::h(&o.dexel, 2.75, 0.05), 0.0);
}

#[test]
fn a_tap_with_no_hole_is_an_error() {
    let o = tap_after("");
    let e = of(&o, "tap-into-metal");
    assert_eq!(e.len(), 1, "{:?}", o.report.issues);
    assert_eq!(e[0].0, Severity::Error);
    assert!(e[0].1.contains("missing or not as deep"), "{e:?}");
    assert!(of(&o, "thread-not-shown").is_empty());
}

#[test]
fn a_tap_in_a_hole_too_small_for_the_tap_drill_is_an_error() {
    let o = tap_after(&drill(2, -12.0));
    let e = of(&o, "tap-into-metal");
    assert_eq!(e.len(), 1, "{:?}", o.report.issues);
    assert_eq!(e[0].0, Severity::Error);
    assert!(e[0].1.contains("smaller than the tap drill"), "{e:?}");
}

#[test]
fn a_tap_deeper_than_its_hole_is_an_error() {
    let o = tap_after(&drill(1, -6.0));
    let e = of(&o, "tap-into-metal");
    assert_eq!(e.len(), 1, "{:?}", o.report.issues);
    assert!(e[0].1.contains("not as deep as the tap"), "{e:?}");
}

#[test]
fn a_tap_with_no_known_thread_has_no_shape() {
    let program = "(T8 T8 6mm tap - TAP D6)\nG21 G90\nT8 M6\nS300 M3\nG0 X0 Y0 Z5\nG84 X0 Y0 Z-10 R1 F300\nG80\nM30\n";
    let o = gcode_sim::run(program, "tap.nc", None, &config("linuxcnc")).unwrap();
    assert_eq!(of(&o, "tool-unknown").len(), 1);
}

#[test]
fn a_hole_one_grid_cell_smaller_in_radius_passes_and_a_smaller_one_does_not() {
    // The tap drill is 5 mm and the grid 0.1 mm: the hole must be cut within 2.4 mm of the axis.
    assert_eq!(tap_after(&drill(3, -12.0)).report.errors, 0, "4.9 mm");
    let o = tap_after(&drill(4, -12.0));
    assert_eq!(of(&o, "tap-into-metal").len(), 1, "4.7 mm");
}
