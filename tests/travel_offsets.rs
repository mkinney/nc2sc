//! The travel of the machine (#18): which work offset a block selects, and programs with very many
//! work offsets. The programs and the travels are made up for the tests.

mod common;

use std::fmt::Write;
use std::time::{Duration, Instant};

use common::config;
use gcode_sim::Outcome;
use gcode_sim::travel::Travel;

/// The first line of a body is line 4.
const HEAD: &str = "G21 G90 G17 G54\nT1 M6\nS5000 M3\n";
const LIMITS: &str = "0,0,0,100,100,100";

fn run(control: &str, body: &str, limits: &str, offsets: &[&str]) -> Outcome {
    let offsets: Vec<String> = offsets.iter().map(|s| s.to_string()).collect();
    let mut cfg = config(control);
    cfg.travel = Travel::parse(Some(limits), &offsets, &[]).unwrap();
    gcode_sim::run(&format!("{HEAD}{body}M30\n"), "t.nc", None, &cfg).unwrap()
}

/// The lines of the findings of a rule.
fn lines(o: &Outcome, rule: &str) -> Vec<usize> {
    let of_rule = o.report.issues.iter().filter(|i| i.rule == rule);
    of_rule.map(|i| i.line).collect()
}

#[test]
fn g80_does_not_take_the_p_of_a_work_offset() {
    // G80 ends a cycle and has no P, so P3 is of G54: X20 is at 110 on the machine.
    for control in ["centroid", "fanuc"] {
        for code in ["G80 G54 P3", "G54 P3 G80", "G90 G80 G54 P3"] {
            let body = format!("G0 X0. Y0.\nG0 Z5.\n{code}\nG0 X20. Y0.\n");
            let o = run(control, &body, LIMITS, &["G54=0,0", "G54 P3=90,0"]);
            assert_eq!(lines(&o, "travel"), [7], "{control} {code}");
            assert!(!o.report.pass, "{control} {code}");
            assert_eq!(o.report.work_offsets, ["G54", "G54 P3"]);
            // Its position is asked for when it is not given.
            let o = run(control, &body, LIMITS, &["G54=0,0"]);
            assert_eq!(lines(&o, "travel-work-offset"), [7], "{control} {code}");
        }
    }
}

#[test]
fn a_p_that_can_be_of_g54_or_of_another_code_is_refused() {
    let body = |code: &str| format!("G0 X0. Y0.\nG0 Z5.\n{code}\nG80\n");
    for control in ["centroid", "fanuc"] {
        // As G54 P3, X20 is at 110 on the machine; as G54 it is at 20.
        for code in [
            "G54 P3 G81 X20. Y0. Z-1. R2. F100",
            "G54 G82 X20. Y0. Z-1. R2. P3 F100",
            "G54 P3 G4 P0.5",
            "G54 G4 P0.5 P3",
        ] {
            let o = run(control, &body(code), LIMITS, &["G54=0,0", "G54 P3=90,0"]);
            assert_eq!(lines(&o, "travel-work-offset"), [6], "{control} {code}");
            assert!(!o.report.pass, "{control} {code}");
            // Without a travel, nothing is said, as before.
            let program = format!("{HEAD}{}M30\n", body(code));
            let o = gcode_sim::run(&program, "t.nc", None, &config(control)).unwrap();
            assert!(lines(&o, "travel-work-offset").is_empty());
            assert_eq!(o.report.work_offsets, ["G54"], "{control} {code}");
        }
        // No work offset has the number 0.5, and a G54 in its own block is clear.
        for code in [
            "G54 G82 X20. Y0. Z-1. R2. P0.5 F100",
            "G54\nG82 X20. Y0. Z-1. R2. P3 F100",
        ] {
            let o = run(control, &body(code), LIMITS, &["G54=0,0"]);
            assert!(lines(&o, "travel-work-offset").is_empty(), "{control}");
        }
    }
}

#[test]
fn a_p_that_can_be_of_a_cycle_kept_from_an_earlier_block_is_refused() {
    let offsets = ["G54=90,0", "G54 P3=0,0"];
    let body =
        |code: &str| format!("G0 X0. Y0.\nG0 Z5.\nG82 X0. Y0. Z1. R2. P0.5 F100\n{code}\nG80\n");
    for control in ["centroid", "fanuc"] {
        // As the dwell of the cycle, X20 is in G54: at 110 on the machine.
        for code in ["G54 X20. P3", "X20. P3 G54", "G54 P3 R3."] {
            let o = run(control, &body(code), LIMITS, &offsets);
            assert_eq!(lines(&o, "travel-work-offset"), [7], "{control} {code}");
            assert!(!o.report.pass, "{control} {code}");
            // Without a travel, nothing is said.
            let program = format!("{HEAD}{}M30\n", body(code));
            let o = gcode_sim::run(&program, "t.nc", None, &config(control)).unwrap();
            assert!(lines(&o, "travel-work-offset").is_empty());
            assert_eq!(o.report.work_offsets, ["G54"], "{control} {code}");
        }
        // Clear: the block runs no hole, or it ends the cycle.
        for code in [
            "G54 P3\nX20.",
            "G80 G54 X20. P3",
            "G54 X20. P3 G80",
            "G54 G0 X20. P3",
            "G54 X20. P3 G0",
        ] {
            let o = run(control, &body(code), LIMITS, &offsets);
            assert!(lines(&o, "travel-work-offset").is_empty(), "{code}");
            assert_eq!(o.report.work_offsets, ["G54", "G54 P3"], "{code}");
        }
    }
}

/// Far above the time of one lookup for each block, and far below that of a scan of all the names
/// for each block.
const LIMIT: Duration = Duration::from_secs(30);

#[test]
fn very_many_work_offsets_do_not_take_quadratic_time() {
    let mut selects = String::new();
    let mut moves = String::from("G0 Z5.\n");
    for p in 1..=200_000 {
        writeln!(selects, "G54.1 P{p}").unwrap();
    }
    for p in 1..=60_000 {
        writeln!(moves, "G54.1 P{p}\nG0 X1. Y1.").unwrap();
    }
    // Without a travel, and with one that each offset is compared with.
    let start = Instant::now();
    let program = format!("{HEAD}{selects}M30\n");
    let o = gcode_sim::run(&program, "t.nc", None, &config("fanuc")).unwrap();
    assert_eq!(o.report.work_offsets.len(), 200_001);
    assert!(start.elapsed() < LIMIT, "selects: {:?}", start.elapsed());

    let start = Instant::now();
    let o = run("fanuc", &moves, "100,100,100", &[]);
    assert_eq!(o.report.travel.unwrap().extents_mm.len(), 120_001);
    assert!(start.elapsed() < LIMIT, "moves: {:?}", start.elapsed());
}
