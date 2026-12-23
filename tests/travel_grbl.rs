//! The travel of the machine (#18) on Grbl (#3), which has one tool for the whole program and runs
//! nothing of a block that it refuses. The programs and the travels are made up for the tests.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

/// The first line of a body is line 3.
const HEAD: &str = "G21 G90 G17 G54\nS5000 M3\n";
const LIMITS: &str = "0,0,0,100,100,100";
const NONE: [usize; 0] = [];

fn run(body: &str, limits: &str, offsets: &[&str], lengths: &[&str]) -> Outcome {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut cfg = config("grbl");
    cfg.travel = Travel::parse(Some(limits), &own(offsets), &own(lengths)).unwrap();
    gcode_sim::run(&format!("{HEAD}{body}M30\n"), "t.nc", None, &cfg).unwrap()
}

/// The lines of the errors of a rule.
fn errors(o: &Outcome, rule: &str) -> Vec<usize> {
    let all = o.report.issues.iter();
    let of_rule = all.filter(|i| i.rule == rule && i.severity == Severity::Error);
    of_rule.map(|i| i.line).collect()
}

#[test]
fn z_before_the_first_t_is_of_the_same_tool() {
    // From 60 to 5 is 55 mm, with one tool: T only names it.
    let body = "G0 X0 Y0 Z60\nT1\nG0 Z5\n";
    let o = run(body, "100,100,50", &[], &[]);
    assert_eq!(errors(&o, "travel"), [5]);
    let o = run(body, "100,100,56", &[], &[]);
    assert!(o.report.pass, "{:?}", o.report.issues);
    // By position: its length holds from the start, and no length of T0 is asked for.
    let body = "G0 X0 Y0 Z95\nT1\nG0 Z5\n";
    let o = run(body, LIMITS, &["G54=0,0,0"], &["T1=10"]);
    assert_eq!(errors(&o, "travel"), [3]);
    assert_eq!(errors(&o, "travel-tool-length"), NONE);
    // A program with no T has tool 0.
    let o = run("G0 X0 Y0 Z95\n", LIMITS, &["G54=0,0,0"], &["T0=10"]);
    assert_eq!(errors(&o, "travel"), [3]);
}

#[test]
fn a_refused_arc_does_not_select_its_work_offset() {
    // R1 cannot reach X10, so Grbl runs nothing of line 4, and X60 is still one of G54 (110).
    let body = "G0 X0 Y0 Z5\nG55 G91 G2 X10 Y0 R1 F100\nG0 X60\n";
    let o = run(body, LIMITS, &["G54=50,0", "G55=0,0"], &[]);
    assert_eq!(errors(&o, "arc"), [4]);
    assert_eq!(errors(&o, "travel"), [5]);
}

#[test]
fn an_arc_that_only_the_travel_check_refuses_is_not_one_that_grbl_refuses() {
    // Grbl runs line 5, G55 included, so X60 is one of G55 (60) and not of G54 (110).
    let body = "G0 X0 Y0 Z5\nG1 X1 F100\nG55 G2 X10 Y0 R45\nG0 X60\n";
    let o = run(body, LIMITS, &["G54=50,50", "G55=0,50"], &[]);
    assert_eq!(errors(&o, "arc"), [5]);
    assert_eq!(errors(&o, "travel"), NONE);
}
