//! Thread mills (#16): a helix in a hole or around a boss, its pitch, and the metal that the mill
//! may meet. Provenance: our own programs; the thread sizes are the public ISO metric ones.

mod common;

use std::time::Instant;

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

/// T5 leaves a boss of 10 mm; T6 goes round it at radius 7.25, two turns up.
const BOSS: &str = "G21 G90 G17\nT5 M6\nS5000 M3\nG0 X26 Y0 Z5\nG1 Z-6 F200\nG1 X10\nG2 I-10\nG0 Z5\nT6 M6\nS3000 M3\nG0 X14 Y0 Z5\nG0 Z-5\nG1 X7.25 F300\nG2 Z-3.5 I-7.25\nG2 Z-2 I-7.25\nG1 X12\nG0 Z5\nM30\n";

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
fn every_arc_that_cuts_the_thread_must_have_the_pitch() {
    let wrong = |mill: &str| {
        let o = run(&bored(1.25, -8.0, mill));
        assert_eq!(errors(&o), ["thread-pitch"], "{mill}");
        assert!(!o.report.pass);
    };
    // Two good turns, then half turns of pitch 1 and 2.
    wrong(&HELIX.replace("Z-2.25", "Z-2.5"));
    // A flat turn in the metal.
    wrong(&HELIX.replace("\nG1 X0", "\nG3 X2 Y0 I-2\nG1 X0"));
    // One turn 2% long among good ones: the mean pitch is still within 1%.
    wrong("G1 Z-6 F300\nG1 X2\nG3 Z-4.5 I-2\nG3 Z-2.97 I-2\nG3 Z-1.47 I-2\nG1 X0");
    // Straight up along the wall.
    wrong(&HELIX.replace("G1 Z-6 F300\nG1 X2", "G1 Z-6.5 F300\nG1 X2\nG1 Z-6"));
    // The half turn apart from the full ones: a wrong pitch, and an entry with no full turn.
    let apart = HELIX.replace(
        "G3 X-2 Y0 Z-2.25 I-2\nG3 X2 Y0 Z-1.5 I2",
        "G1 X0\nG1 X2\nG3 X-2 Y0 Z-2.5 I-2",
    );
    let o = run(&bored(1.25, -8.0, &apart));
    assert_eq!(errors(&o), ["thread-pitch", "thread-pitch"]);
}

#[test]
fn each_hole_needs_a_full_turn() {
    // A good thread at X0, then a half turn alone in a second hole at X-12.
    let p = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-8 F200\nG1 X1.25\nG3 I-1.25\nG0 Z5\nG0 X-12\nG1 Z-8\nG1 X-10.75\nG3 I-1.25\nG0 Z5\nT6 M6\nS3000 M3\nG0 X0 Y0 Z5\nMILL\nG0 Z5\nG0 X-12\nG1 Z-6\nG1 X-10\nG3 X-14 Z-5.25 I-2\nG1 X-12\nG0 Z5\nM30\n";
    let o = run(&p.replace("MILL", HELIX));
    assert_eq!(errors(&o), ["thread-pitch"], "{:?}", o.report.issues);
    assert_eq!(o.report.run.threads_count, 1);
}

/// Bores of 8.5 mm at X0 and X6, which overlap; one good turn in the first, then `next`.
fn two_bores(next: &str) -> Outcome {
    let bores = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-8 F200\nG1 X1.25\nG3 I-1.25\nG1 X0\nG0 Z5\nG0 X6\nG1 Z-8\nG1 X7.25\nG3 I-1.25\nG1 X6\nG0 Z5\n";
    let first = "T6 M6\nS3000 M3\nG0 X0 Y0 Z5\nG1 Z-6 F300\nG1 X-2\nG3 Z-4.5 I2\n";
    run(&format!("{bores}{first}{next}\nG0 Z5\nM30\n"))
}

#[test]
fn a_thread_does_not_stand_in_for_a_part_of_one_at_another_axis() {
    for next in [
        // A half turn at a wrong pitch and at the right one, after a feed through cleared space.
        "G1 X0\nG1 X6\nG1 X8\nG3 X4 Z-3.5 I-2\nG1 X6",
        "G1 X0\nG1 X6\nG1 X8\nG3 X4 Z-3.75 I-2\nG1 X6",
        // After one feed that starts and ends in metal.
        "G1 X8\nG3 X4 Z-3.75 I-2\nG1 X6",
        // A cut into the second wall with no turn.
        "G1 X0\nG1 X6\nG1 X8\nG1 X6",
        // The same after one feed that starts and ends in metal.
        "G1 X8\nG1 X6",
    ] {
        let o = two_bores(next);
        assert_eq!(errors(&o), ["thread-pitch"], "{next}");
        assert!(!o.report.pass);
    }
    // A whole turn there is a second thread.
    let o = two_bores("G1 X0\nG1 X6\nG1 X8\nG3 Z-3 I-2\nG1 X6");
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert_eq!(o.report.run.threads_count, 2);
}

#[test]
fn a_straight_move_through_cleared_space_ends_the_cut() {
    // One good turn, then a feed into the opposite wall, where the new thread is half a pitch away.
    let turn = "G1 Z-6 F300\nG1 X2\nG3 Z-4.5 I-2\n";
    for (exit, line) in [("G1 X0\nG1 X-2\nG1 X0", 17), ("G1 X-2\nG1 X0", 16)] {
        let o = run(&bored(1.25, -8.0, &format!("{turn}{exit}")));
        assert_eq!(errors(&o), ["thread-pitch"], "{exit}");
        let at = o.report.issues.iter().find(|i| i.rule == "thread-pitch");
        assert_eq!(at.map(|i| i.line), Some(line), "{exit}");
        assert!(!o.report.pass);
    }
    for mill in [
        // A whole turn from the opposite wall.
        format!("{turn}G1 X-2\nG3 Z-3 I2\nG1 X0"),
        // In and out in two feeds each.
        "G1 Z-6 F300\nG1 X1.6\nG1 X2\nG3 Z-4.5 I-2\nG1 X1.6\nG1 X0".to_string(),
    ] {
        let o = run(&bored(1.25, -8.0, &mill));
        assert!(o.report.pass, "{mill}: {:?}", o.report.issues);
    }
}

#[test]
fn a_close_fitting_mill_leaves_the_metal_too() {
    // Hole, mill, pitch and grid (mm): the mill stands free at the axis, with 0.05 to 0.1 mm around it.
    for (hole, mill, pitch, cell) in [
        (2.5, 2.4, 0.5, 0.1),
        (2.5, 2.4, 0.5, 0.05),
        (5.0, 4.8, 1.0, 0.1),
        (5.0, 4.8, 1.0, 0.05),
        (4.2, 4.0, 0.8, 0.05),
    ] {
        let c = Config {
            tools: tools::parse_table(&format!("1 flat 2\n6 threadmill {mill} pitch={pitch}\n"))
                .unwrap(),
            resolution: cell,
            ..config("linuxcnc")
        };
        // The mill cuts out to the major diameter: M3x0.5, M6x1 and M5x0.8.
        let r = (hole + pitch - mill) / 2.0;
        let turn = format!("G1 Z-6 F300\nG1 X{r:.3}\nG3 Z{:.3} I-{r:.3}\n", pitch - 6.0);
        let errors_of = |exit: &str| {
            let p = bored((hole - 2.0) / 2.0, -8.0, &format!("{turn}{exit}"));
            let o = gcode_sim::run(&p, "mill.nc", None, &c).unwrap();
            assert_eq!(o.report.pass, errors(&o).is_empty());
            errors(&o)
        };
        let what = format!("{hole} {mill} {cell}");
        assert!(errors_of("G1 X0").is_empty(), "{what}");
        for wrong in [
            format!("G1 X0\nG1 X-{r:.3}\nG1 X0"),
            format!("G1 X-{r:.3}\nG1 X0"),
        ] {
            assert_eq!(errors_of(&wrong), ["thread-pitch"], "{what}: {wrong}");
        }
    }
}

#[test]
fn a_lead_out_arc_through_cleared_space_ends_the_cut() {
    // The arc joins the thread, crosses the hole and goes into the opposite wall with no turn.
    let turn = "G1 Z-6 F300\nG1 X2\nG3 Z-4.5 I-2\n";
    let o = run(&bored(
        1.25,
        -8.0,
        &format!("{turn}G2 X-2 Y0 I-2 J3\nG1 X0"),
    ));
    assert_eq!(errors(&o), ["thread-pitch"], "{:?}", o.report.issues);
    // One that ends in the hole is a lead-out.
    let o = run(&bored(1.25, -8.0, &format!("{turn}G3 X0 Y0 I-1\nG0 Z5")));
    assert!(o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn only_the_turn_in_metal_counts_as_the_full_turn() {
    // One turn of the right pitch each. Down from above the stock, only its last quarter is in
    // metal; up from Z-0.375, only its first quarter.
    let down = "G1 Z1.125 F300\nG1 X2\nG3 X2 Y0 Z-0.375 I-2\nG1 X0";
    let up = "G1 Z-0.375 F300\nG1 X2\nG3 X2 Y0 Z1.125 I-2\nG1 X0";
    // Just short of a turn in metal.
    let short = "G1 Z0.1 F300\nG1 X2\nG3 X2 Y0 Z-1.4 I-2\nG1 X0";
    for mill in [down, up, short] {
        let o = run(&bored(1.25, -8.0, mill));
        assert_eq!(errors(&o), ["thread-pitch"], "{mill}");
        assert!(!o.report.pass);
    }
    // The last quarter turn is in air, in a counterbore of 14 mm down to Z-3.
    let bore = "G1 Z-3 F200\nG1 X4\nG3 I-4\nG1 X0\nG0 Z5\nT6 M6";
    let p = bored(
        1.25,
        -8.0,
        "G1 Z-3.375 F300\nG1 X2\nG3 X2 Y0 Z-1.875 I-2\nG1 X0",
    );
    let o = run(&p.replace("T6 M6", bore));
    assert_eq!(errors(&o), ["thread-pitch"], "{:?}", o.report.issues);
}

#[test]
fn a_full_turn_in_metal_passes_from_or_to_the_top_of_the_stock() {
    for mill in [
        // Exactly one turn, down from the top face and up to it.
        "G1 Z0 F300\nG1 X2\nG3 X2 Y0 Z-1.5 I-2\nG1 X0",
        "G1 Z-1.5 F300\nG1 X2\nG3 X2 Y0 Z0 I-2\nG1 X0",
        // A turn and a quarter in metal after three quarters in air.
        "G1 Z1.125 F300\nG1 X2\nG3 X2 Y0 Z-0.375 I-2\nG3 X2 Y0 Z-1.875 I-2\nG1 X0",
    ] {
        let o = run(&bored(1.25, -8.0, mill));
        assert!(o.report.pass, "{mill}: {:?}", o.report.issues);
        assert_eq!(o.report.run.threads_count, 1);
    }
}

#[test]
fn a_lead_arc_and_rounded_arcs_pass() {
    // A half turn in from the axis, with a rise that is not the pitch, and one out.
    let leads = HELIX
        .replace("G1 X2\n", "G3 X2 Y0 Z-6 I1\n")
        .replace("\nG1 X0", "\nG3 X0 Y0 Z-1.3 I-1");
    // Eighths of a turn, whose rise of 0.1875 mm is written with three decimals.
    let mut eighths = String::from("G1 Z-6 F300\nG1 X2");
    for k in 1..=16 {
        let a = std::f64::consts::FRAC_PI_4 * f64::from(k);
        let b = a - std::f64::consts::FRAC_PI_4;
        eighths += &format!(
            "\nG3 X{:.4} Y{:.4} Z{:.3} I{:.4} J{:.4}",
            2.0 * a.cos(),
            2.0 * a.sin(),
            -6.0 + 0.1875 * f64::from(k),
            -2.0 * b.cos(),
            -2.0 * b.sin()
        );
    }
    eighths += "\nG1 X0 Y0";
    for mill in [leads, eighths] {
        let o = run(&bored(1.25, -8.0, &mill));
        assert!(o.report.pass, "{mill}: {:?}", o.report.issues);
        assert_eq!(o.report.run.threads_count, 1);
    }
}

/// The program with every X moved by `dx`.
fn moved(text: &str, dx: f64) -> String {
    let word = |w: &str| match w.strip_prefix('X') {
        Some(x) => format!("X{:.4}", x.parse::<f64>().unwrap() + dx),
        None => w.to_string(),
    };
    let line = |l: &str| l.split(' ').map(word).collect::<Vec<_>>().join(" ");
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_milled_thread_over_the_edge_of_the_stock_is_an_error() {
    // The stock ends at X20. The hole's thread is 10 mm across, the crest of the boss 10.12 mm.
    let hole = bored(1.25, -8.0, HELIX);
    for (text, good, bad) in [(hole.as_str(), 15.0, 15.4), (BOSS, 14.9, 15.1)] {
        let o = run(&moved(text, good));
        assert!(o.report.pass, "{good}: {:?}", o.report.issues);
        for dx in [bad, 19.0] {
            let o = run(&moved(text, dx));
            assert_eq!(errors(&o), ["thread-hole"], "{dx}");
            assert!(!o.report.pass);
        }
    }
}

#[test]
fn a_thread_mill_with_no_spindle_speed_is_an_error() {
    let o = run(&bored(1.25, -8.0, HELIX).replace("S3000 M3", "S0 M3"));
    assert!(errors(&o).contains(&"cut-spindle-off"));
    assert!(!o.report.pass);
}

#[test]
fn a_helix_of_many_turns_costs_no_more_for_each_turn() {
    // The same circles above the stock: apart (they turn back, so none goes on), and all one helix.
    let time = |two: &str| {
        let p = bored(1.25, -8.0, &format!("G1 X2 F300\n{}", two.repeat(4000)));
        let start = Instant::now();
        assert_eq!(run(&p).report.run.rapid_into_stock, 0);
        start.elapsed()
    };
    let apart = time("G3 I-2\nG2 I-2\n");
    let joined = time("G3 I-2\nG3 I-2\n");
    assert!(joined < apart * 4, "{joined:?}, and apart {apart:?}");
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
    let o = run(BOSS);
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
