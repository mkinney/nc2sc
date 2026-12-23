//! The travel of the machine (#18) with cutter compensation (#1) and with M61: the tool centre is
//! what must stay in the travel, and each position keeps the work offset and the tool it was
//! written with. The programs and the travels are made up for the tests.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

/// T1 is a 6 mm flat end mill: the radius is 3 mm. The first line of a body is line 4.
const HEAD: &str = "G21 G90 G17 G54\nT1 M6\nS5000 M3\n";
const LIMITS: &str = "0,0,0,100,100,100";
const NONE: [usize; 0] = [];

fn run(body: &str, limits: &str, offsets: &[&str], lengths: &[&str]) -> Outcome {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut cfg = config("linuxcnc");
    cfg.travel = Travel::parse(Some(limits), &own(offsets), &own(lengths)).unwrap();
    gcode_sim::run(&format!("{HEAD}{body}M30\n"), "t.nc", None, &cfg).unwrap()
}

/// The lines of the errors of a rule.
fn errors(o: &Outcome, rule: &str) -> Vec<usize> {
    let of_rule = |i: &&gcode_sim::issue::Issue| i.rule == rule && i.severity == Severity::Error;
    o.report
        .issues
        .iter()
        .filter(of_rule)
        .map(|i| i.line)
        .collect()
}

fn said(o: &Outcome, rule: &str) -> String {
    let mut texts = o.report.issues.iter().filter(|i| i.rule == rule);
    texts.next().map(|i| i.text.clone()).unwrap_or_default()
}

#[test]
fn the_tool_centre_is_checked_not_the_programmed_path() {
    // Along +X with G41 the centre is 3 mm above the programmed Y.
    let body =
        |y: &str| format!("G0 X10 Y50 Z5\nG41 D1 G1 X10 Y{y} F500\nG1 X50\nG40\nG1 X50 Y50\n");
    let o = run(&body("96.9"), LIMITS, &["G54=0,0"], &[]);
    assert!(o.report.pass, "{:?}", o.report.issues);
    let o = run(&body("97.1"), LIMITS, &["G54=0,0"], &[]);
    assert_eq!(errors(&o, "travel"), [5]);
    assert!(said(&o, "travel").contains("Y goes to 100.100, 0.100 mm past"));
}

#[test]
fn a_compensated_corner_across_two_work_offsets_is_refused() {
    // The Y of the lead-in is still a number of G54. By the numbers line 7 goes up (99 to 120) and
    // the centre is at X27; on the machine it goes down (99 to 70) and the centre is at X33.
    let body = "G0 X10 Y99 Z5\nG55\nG41 D1 G1 X30 F500\nG1 Y120\nG40\nG1 X10\n";
    let on = ["G54=0,0", "G55=0,-50"];
    let o = run(body, "0,0,0,32,100,100", &on, &[]);
    assert_eq!(errors(&o, "cutter-comp"), [7]);
    assert!(said(&o, "cutter-comp").contains("another work offset"));
    // Written again in G55 before the corner, it is followed: the centre goes down at X33.
    let body = "G0 X10 Y99 Z5\nG55\nG0 Y120\nG41 D1 G1 X30 F500\nG1 Y90\nG40\nG1 X10\n";
    let o = run(body, "0,0,0,32,100,100", &on, &[]);
    assert_eq!(errors(&o, "cutter-comp"), NONE);
    assert_eq!(errors(&o, "travel"), [7]);
}

#[test]
fn a_held_move_keeps_the_work_offset_of_its_own_block() {
    // The lead-in is moved when line 7 is read. Its Y80 is a number of G54, not of G55 (130).
    let body = "G0 X10 Y80 Z5\nG55\nG41 D1 G1 X30 F500\nG1 Y40\nG40\nG1 X10\n";
    let o = run(body, LIMITS, &["G54=0,0", "G55=0,50"], &[]);
    assert_eq!(errors(&o, "cutter-comp"), [7]);
    assert_eq!(errors(&o, "travel"), NONE);
}

#[test]
fn the_end_of_an_offset_keeps_its_work_offset_when_the_lead_out_is_refused() {
    // The lead-out is too short. The tool first goes to the programmed X88 of G54, not of G55 (103).
    let body = "G0 X10 Y50 Z5\nG41 D1 G1 X10 Y60 F500\nG1 X88\nG40\nG55\nG1 X84\n";
    let o = run(body, LIMITS, &["G54=0,0", "G55=15,0"], &[]);
    assert_eq!(errors(&o, "cutter-comp"), [9]);
    assert_eq!(errors(&o, "travel"), NONE);
}

#[test]
fn an_offset_arc_of_too_many_chords_is_refused_not_made_coarse() {
    // The programmed circle (radius 1) needs fewer than 100,000 chords, its offset (radius 4) more.
    let body = |p: &str| {
        format!("G0 X0 Y-20 Z5\nG42 D1 G1 X0 Y-1 F500\nG3 X0 Y-1 I0 J1 P{p}\nG40\nG1 X0 Y-20\n")
    };
    let on = ["G54=50,50"];
    assert_eq!(
        errors(&run(&body("2"), LIMITS, &on, &[]), "cutter-comp"),
        NONE
    );
    let o = run(&body("1500"), LIMITS, &on, &[]);
    assert_eq!(errors(&o, "cutter-comp"), [6]);
    assert!(said(&o, "cutter-comp").contains("more than 100000 chords"));
}

#[test]
fn m61_names_a_tool_and_z_stays_where_it_is() {
    let on = ["G54=0,0,0"];
    let up = "G0 X0 Y0 Z90\nM61 Q2\nG91 G0 Z5\n";
    // The machine is at 90 + 10 with T1, and goes 5 up, whatever the length of T2 is.
    let o = run(up, LIMITS, &on, &["T1=10", "T2=0"]);
    assert_eq!(errors(&o, "travel"), [6]);
    // A move of X does not move Z to the length of T2 (110).
    let o = run(
        "G0 X0 Y0 Z90\nM61 Q2\nG0 X5\n",
        LIMITS,
        &on,
        &["T1=10", "T2=20"],
    );
    assert_eq!(errors(&o, "travel"), NONE);
    // A Z that is written after it is one of T2.
    let o = run(
        "G0 X0 Y0 Z90\nM61 Q2\nG0 Z95\n",
        LIMITS,
        &on,
        &["T1=10", "T2=0"],
    );
    assert_eq!(errors(&o, "travel"), NONE);
    // A cycle returns to the Z it started from, which T1 wrote.
    let cycle = "G0 X0 Y0 Z90\nM61 Q2\nG98 G81 X1 Z1 R2 F100\nG80\nG91 G0 Z5\n";
    let o = run(cycle, LIMITS, &on, &["T1=10", "T2=0"]);
    assert_eq!(errors(&o, "travel"), [8]);
}
