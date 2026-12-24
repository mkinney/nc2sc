//! The repeat count of a canned cycle (#110): the word of each control, the counts that are refused,
//! and M66 in the block of a hole.
//! Provenance: our own programs, with results known by hand; the rules are those of `data/ncfacts`,
//! with their pages in `src/repeat.rs`.

mod common;

use common::{config, h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X10. Y5. Z5.\n";
const HOLE: &str = "G98 G81 X5. Y5. Z-2. R1. F100.";

fn go(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None)
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// A hole of 2 mm at this X, and Y5.
fn deep(o: &Outcome, x: f64) -> bool {
    h(&o.dexel, x, 5.0) < -1.9
}

#[test]
fn a_count_that_is_not_a_whole_number_from_zero_up_is_an_error() {
    for (control, l) in [
        ("linuxcnc", 'L'),
        ("tormach", 'L'),
        ("haas", 'L'),
        ("fanuc", 'K'),
        ("centroid", 'K'),
    ] {
        for n in ["-1", "0.4", "1.5", "1.00000000000000001"] {
            let o = go(control, &format!("{HOLE} {l}{n}"));
            assert_eq!(errors(&o), [("cycle", 5)], "{control} {l}{n}");
        }
        for n in ["1", "2"] {
            let o = go(control, &format!("{HOLE} {l}{n}"));
            assert!(errors(&o).is_empty() && deep(&o, 5.0), "{control} {l}{n}");
        }
    }
}

#[test]
fn a_count_of_zero() {
    // An error on LinuxCNC (p.963) and PathPilot (KB 1100MX p.16); no Centroid fact.
    for (control, zero) in [("linuxcnc", "L0"), ("tormach", "L0"), ("centroid", "K0")] {
        let o = go(control, &format!("{HOLE} {zero}"));
        assert_eq!(errors(&o), [("cycle", 5)], "{control}");
    }
    // It stores the data on FANUC (p.40) and Haas (p.462): no hole here, one at the next X and Y.
    for (control, zero) in [("fanuc", "K0"), ("haas", "L0")] {
        let o = go(control, &format!("{HOLE} {zero}\nX15. Y5."));
        assert_eq!(errors(&o), [], "{control}");
        assert!(!deep(&o, 5.0) && deep(&o, 15.0), "{control}");
    }
    // Haas goes to the X and Y (96-8210 p.465), so the next G91 step starts there. No fact says it
    // of FANUC.
    let step = |zero: &str| format!("{HOLE} {zero}\nG91 X10. R-4. Z-3.");
    let o = go("haas", &step("L0"));
    assert_eq!(errors(&o), []);
    assert!(deep(&o, 15.0) && !deep(&o, 5.0));
    assert_eq!(errors(&go("fanuc", &step("K0"))), [("cycle", 6)]);
}

/// The controls that take a count of zero, and whose facts do not say if the tool moves on it.
const ZERO: [(&str, &str); 3] = [("fanuc", "K0"), ("mach3", "L0"), ("mach4", "L0")];
const START: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\n";

#[test]
fn a_count_of_zero_where_the_tool_is_keeps_its_place() {
    for (control, zero) in ZERO {
        // Two holes with a wall between them: the move of line 11 goes through it.
        let wall = |last: &str| {
            let text = format!(
                "{START}G0 X-10. Y0. Z5.\nG1 Z-3. F100.\nG0 Z5.\nG0 X10. Y0.\nG1 Z-3. F100.\nG98 G81 X10. Y0. Z-5. R1. {zero} F100.\nG80\n{last}\nG0 Z5.\nM30\n"
            );
            run(control, &text, None)
        };
        let o = wall("G0 X-10. Y0.");
        assert_eq!(errors(&o), [("rapid-into-stock", 11)], "{control}");
        let o = wall("G1 X-10. Y0.");
        assert_eq!(errors(&o), [], "{control}");
        assert!(h(&o.dexel, 0.0, 0.0) < -2.9, "{control}: the slot is cut");
        // The data of a list of holes, each with one axis word.
        for first in ["X0. Y0. Z-3. R1.", "Y0. Z-3. R1.", "G91 X0. Y0. Z-4. R-4."] {
            if first.starts_with("G91") && control != "fanuc" {
                continue; // Mach3 and Mach4: G91 levels are an error of their own (`mach.rs`).
            }
            let text = format!(
                "{START}G0 X0. Y0.\nG0 Z5.\nG99 G81 {first} {zero} F100.\nG90 X10. Z-3. R1.\nX-10.\nG80\nG0 Z5.\nM30\n"
            );
            let o = run(control, &text, None);
            assert_eq!(errors(&o), [], "{control} {first}");
            let at = |x: f64| h(&o.dexel, x, 0.0) < -2.9;
            assert!(at(10.0) && at(-10.0) && !at(0.0), "{control} {first}");
        }
    }
}

#[test]
fn a_move_from_an_unknown_place_after_a_count_of_zero() {
    for (control, zero) in ZERO {
        let go = |z: &str, last: &str| {
            let text = format!(
                "{START}G0 X-10. Y0. Z5.\nG1 Z{z} F100.\nG98 G81 X10. Y0. Z-5. R1. {zero} F100.\nG80\n{last}\nM30\n"
            );
            run(control, &text, None)
        };
        // In the air it does not matter where the tool starts.
        for last in ["G0 X0. Y0.\nG1 Z-3.", "G0 X0. Y0. Z1.\nG1 X5. Z-1."] {
            assert_eq!(errors(&go("2.", last)), [], "{control} {last}");
        }
        // It matters here: the tool does not come down at the end of the move.
        for last in ["G1 X0. Y0. Z-3.", "G1 X0. Z-3."] {
            let o = go("2.", last);
            assert_eq!(errors(&o), [("unknown-xy", 8)], "{control} {last}");
            assert_eq!(h(&o.dexel, 0.0, 0.0), 0.0, "{control} {last}");
        }
        // The cycle block itself may go through the part, also when the next move is up.
        let o = go("-3.", "G0 Z5.");
        assert_eq!(errors(&o), [("unknown-xy", 6)], "{control}");
        let o = go("-3.", "G0 X0. Y0.");
        let both = [("unknown-xy", 6), ("unknown-xy", 8)];
        assert_eq!(errors(&o), both, "{control}");
    }
}

/// The tool may go to the X and Y of the block, so they must be in the travel (#18).
#[test]
fn the_travel_check_sees_the_place_of_a_count_of_zero() {
    for (control, zero) in ZERO {
        let go = |travel: &str, offsets: &[&str], block: &str| {
            let mut cfg = config(control);
            let offsets: Vec<String> = offsets.iter().map(|s| s.to_string()).collect();
            cfg.travel = Travel::parse(Some(travel), &offsets, &[]).unwrap();
            let text = format!("{START}G0 X0. Y0. Z5.\n{block} {zero} F100.\nG80\nM30\n");
            errors(&gcode_sim::run(&text, "t.nc", None, &cfg).unwrap())
        };
        let hole = |xy: &str| format!("G98 G81 {xy} Z-2. R1.");
        let size = "40,40,40";
        assert_eq!(
            go(size, &[], &hole("X100. Y0.")),
            [("travel", 5)],
            "{control}"
        );
        assert_eq!(
            go(size, &[], &hole("X0. Y-41.")),
            [("travel", 5)],
            "{control}"
        );
        assert_eq!(go(size, &[], &hole("X39. Y0.")), [], "{control}");
        // The same number in another work offset is another place.
        let limits = "-50,-50,-50,50,50,50";
        let offsets = ["G54=0,0", "G55=60,0"];
        let other = format!("G55 {}", hole("X0. Y0."));
        assert_eq!(go(limits, &offsets, &other), [("travel", 5)], "{control}");
        assert_eq!(go(limits, &offsets, &hole("X0. Y0.")), [], "{control}");
    }
}

/// How far the tool goes is not known, so the travel cannot be checked.
#[test]
fn an_incremental_count_of_zero_from_an_unknown_place_is_an_error() {
    let zero = [("haas", "L0"), ZERO[0]];
    for (control, zero) in zero {
        for travel in [None, Some("-50,-50,-50,50,50,50")] {
            let go = |lines: &str| {
                let mut cfg = config(control);
                cfg.travel = Travel::parse(travel, &[], &[]).unwrap();
                let text = format!("{START}G0 X0. Y0. Z5.\n{lines}\nG80\nM30\n");
                errors(&gcode_sim::run(&text, "t.nc", None, &cfg).unwrap())
            };
            let cycle = |xy: &str| format!("G91 G98 G81 {xy} Z-3. R-4. {zero} F100.");
            let one = go(&format!("G53 G0 X0.\n{}", cycle("X100. Y0.")));
            assert_eq!(one, [("cycle", 6)], "{control}");
            // A step of zero says nothing about the place.
            let none = go(&format!("G53 G0 X0.\n{}", cycle("Y0.")));
            assert_eq!(none, [], "{control}");
        }
    }
    // The second step counts from a place that the first one leaves open.
    let two = "G91 G98 G81 X5. Z-3. R-4. K0 F100.\nX5. K0";
    assert_eq!(errors(&go("fanuc", two)), [("cycle", 6)]);
}

/// X0 of G55 is not X0 of G54, so what is counted from it is not known (Codex, 4ff866d4).
#[test]
fn a_count_of_zero_at_the_same_number_of_another_work_offset() {
    for (control, zero) in ZERO {
        let go = |offset: &str, next: &str| {
            let mut cfg = config(control);
            let offsets = ["G54=0,0".to_string(), "G55=45,0".to_string()];
            cfg.travel = Travel::parse(Some("-50,-50,-50,50,50,50"), &offsets, &[]).unwrap();
            let text = format!(
                "{START}G54 G0 X0. Y0. Z5.\n{offset} G98 G81 X0. Y0. Z-2. R1. {zero} F100.\nG80\n{next}\nM30\n"
            );
            errors(&gcode_sim::run(&text, "t.nc", None, &cfg).unwrap())
        };
        assert_eq!(go("G55", "G91 G0 X10."), [("position", 7)], "{control}");
        assert_eq!(go("G54", "G91 G0 X10."), [], "{control}");
        assert_eq!(go("G55", "G90 G0 X4. Y0."), [], "{control}");
        assert_eq!(go("G55", "G90 G0 X10. Y0."), [("travel", 7)], "{control}");
    }
}

#[test]
fn a_count_of_zero_in_polar_coordinates() {
    let go = |zero: &str, next: &str| {
        let text = format!(
            "{START}G0 X10. Y0. Z5.\nG16\nG99 G81 X10. Y0. Z-3. R1. F100.\n{zero} K0\n{next}\nG80\nG15\nG0 Z5.\nM30\n"
        );
        run("fanuc", &text, None)
    };
    // The same place, and the same radius for the next hole.
    let o = go("X10. Y0.", "Y90.");
    assert_eq!(errors(&o), []);
    assert!(h(&o.dexel, 0.0, 10.0) < -2.9);
    // Another radius: no fact says which one the next hole has.
    assert_eq!(errors(&go("X15. Y0.", "Y90.")), [("cycle", 8)]);
    assert_eq!(errors(&go("X15. Y0.", "X15. Y90.")), []);
    // The same for a move after the cycle.
    assert_eq!(errors(&go("X15. Y0.", "G80\nG0 Y90.")), [("position", 9)]);
    assert_eq!(errors(&go("X15. Y0.", "G80\nG0 X10. Y90.")), []);
}

#[test]
fn centroid_counts_with_k() {
    // CNC12 mill manual p.259; the L of G83 is a dwell (p.267).
    let o = go("centroid", "G91 G99 G81 X-5. R-4. Z-3. K3 F100.\nG90");
    assert_eq!(errors(&o), []);
    assert!(deep(&o, 5.0) && deep(&o, 0.0) && deep(&o, -5.0));
    let o = go("centroid", "G91 G99 G83 X-5. R-4. Z-3. Q1. L3 F100.\nG90");
    assert_eq!(errors(&o), []);
    assert!(deep(&o, 5.0) && !deep(&o, -2.0));
    let o = go("centroid", "G98 G83 X5. Y5. Z-2. R1. Q1. L0 F100.");
    assert!(errors(&o).is_empty() && deep(&o, 5.0));
    let o = go("centroid", &format!("{HOLE} L3"));
    assert_eq!(errors(&o), [("cycle", 5)]);
}

#[test]
fn m66_with_l_in_the_block_of_a_hole_is_an_error() {
    // The L of M66 is its wait mode (LinuxCNC p.982, PathPilot KB 1100MX p.21).
    for control in ["linuxcnc", "tormach"] {
        for l in ["L0", "L3 Q1"] {
            let o = go(control, &format!("{HOLE}\nX15. M66 P1 {l}"));
            assert_eq!(errors(&o), [("cycle", 6)], "{control} {l}");
        }
        for fine in ["M66 P1 L0\nX15.", "X15. M66 P1"] {
            let o = go(control, &format!("{HOLE}\n{fine}"));
            assert!(errors(&o).is_empty() && deep(&o, 15.0), "{control} {fine}");
        }
    }
    // No FANUC fact names M66.
    let o = go("fanuc", &format!("{HOLE}\nX15. M66 P1 L0"));
    assert_eq!(errors(&o), [("code-not-interpreted", 6), ("cycle", 6)]);
    // M66 is a relay with no L on Haas (96-8210 p.480), so the L is that of the cycle.
    let o = go("haas", &format!("{HOLE}\nX15. M66 L1"));
    assert_eq!(errors(&o), []);
}

#[test]
fn an_l_on_fanuc_is_no_count() {
    // L is of the Series 15 format only (B-64694EN-2/01 p.207); L1 is one hole either way.
    assert_eq!(errors(&go("fanuc", &format!("{HOLE} L1"))), []);
    assert_eq!(errors(&go("fanuc", &format!("{HOLE} L2"))), [("cycle", 5)]);
}
