//! The travel of the machine (#18) on the controls with work offsets other than G54 to G59: each
//! one is checked by its own position, or its moves are an error, never taken as G54. The Okuma
//! codes are from ncfacts `okuma-osp-p200m` (G15 Hn for the blocks after it, G16 Hn for its own
//! block, the offset used last before the first G15; pages in `src/okuma_sources.rs`). The programs
//! and the travels are made up for the tests.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

const LIMITS: &str = "0,0,0,100,100,100";

fn run(control: &str, program: &str, offsets: &[&str]) -> Outcome {
    let offsets: Vec<String> = offsets.iter().map(|s| s.to_string()).collect();
    let mut cfg = config(control);
    cfg.travel = Travel::parse(Some(LIMITS), &offsets, &[]).unwrap();
    gcode_sim::run(program, "t.nc", None, &cfg).unwrap()
}

/// The travel findings that are not notes, as (rule, line); an error among them fails the run.
fn found(o: &Outcome) -> Vec<(&'static str, usize)> {
    let issues = o.report.issues.iter();
    let of_travel = issues.filter(|i| i.rule.starts_with("travel") && i.severity != Severity::Note);
    let failed = of_travel.clone().any(|i| i.severity == Severity::Error);
    assert_eq!(o.report.pass, !failed, "{:?}", o.report.issues);
    of_travel.map(|i| (i.rule, i.line)).collect()
}

/// The lines of the errors of rule `arc`.
fn arc_errors(o: &Outcome) -> Vec<usize> {
    let arcs = o.report.issues.iter().filter(|i| i.rule == "arc");
    arcs.filter(|i| i.severity == Severity::Error)
        .map(|i| i.line)
        .collect()
}

/// The work offsets whose positions were checked against the limits.
fn by_position(o: &Outcome) -> Vec<String> {
    let travel = o.report.travel.as_ref().expect("a travel report");
    let checked = travel.extents_mm.iter().filter(|e| e.checked == "position");
    let mut names: Vec<String> = checked.map(|e| e.work_offset.clone()).collect();
    names.dedup();
    names
}

/// The program of the review of PR 89: two Okuma work offsets, and G54 the only one given.
const OKUMA_TWO: &str = "G21 G90\nG15 H1\nG0 X0. Y0.\nG15 H2\nG0 X90.\nM2\n";

#[test]
fn okuma_offsets_are_not_taken_as_g54() {
    let o = run("okuma", OKUMA_TWO, &["G54=0,0"]);
    assert_eq!(
        found(&o),
        [("travel-work-offset", 3), ("travel-work-offset", 5)]
    );
    assert_eq!(by_position(&o), Vec::<String>::new());
    let text = |line| o.report.issues.iter().find(|i| i.line == line).unwrap();
    assert!(text(5).text.contains("--work-offset \"G15 H2=X,Y,Z\""));
}

#[test]
fn okuma_offsets_are_checked_by_their_h_number() {
    // In H2, X90 is at 110 on the machine.
    let o = run("okuma", OKUMA_TWO, &["G15 H1=0,0", "G15 H2=20,0"]);
    assert_eq!(found(&o), [("travel", 5)]);
    assert_eq!(by_position(&o), ["G15 H1", "G15 H2"]);
    let o = run("okuma", OKUMA_TWO, &["G15 H1=0,0", "g15 h2=0,0"]);
    assert_eq!(found(&o), []);
}

#[test]
fn okuma_g16_is_its_offset_for_its_own_block_only() {
    // X90 of the G16 block is in H2 (110); X95 after it is in H1 again (95).
    let program = "G21 G90\nG15 H1\nG0 X0. Y0.\nG16 H2 G0 X90.\nG0 X95.\nM2\n";
    let o = run("okuma", program, &["G15 H1=0,0", "G15 H2=20,0"]);
    assert_eq!(found(&o), [("travel", 4)]);
    let o = run("okuma", program, &["G15 H1=0,0"]);
    assert_eq!(found(&o), [("travel-work-offset", 4)]);
}

#[test]
fn okuma_moves_before_the_first_g15_are_not_checked_by_position() {
    // The control keeps the offset used last, which no --work-offset can name.
    let program = "G21 G90\nG0 X0. Y0.\nG15 H1\nG0 X10.\nM2\n";
    let o = run("okuma", program, &["G54=0,0", "G15 H1=0,0"]);
    assert_eq!(found(&o), [("travel-work-offset", 2)]);
    let issue = o.report.issues.iter().find(|i| i.line == 2).unwrap();
    assert!(
        issue.text.contains("before the first G15"),
        "{}",
        issue.text
    );
    assert_eq!(by_position(&o), ["G15 H1"]);
    // Without work offsets, the size is compared, and that is all that is said.
    let o = run("okuma", program, &[]);
    assert_eq!(found(&o), []);
}

#[test]
fn other_extended_offsets_are_checked_by_their_own_name() {
    let head = "G21 G90 G17 G54\nT1 M6\nS5000 M3\nG0 X0. Y0.\nG0 Z5.\n";
    // (control, code in the program, the name that --work-offset gives)
    for (control, code, name) in [
        ("haas", "G54.1 P1", "G54.1 P1"),
        ("mazak", "G54.1 P2", "G54.1 P2"),
        ("mazak", "G54.1", "G54.1 P1"),
        ("mazak", "G54.1 P0", "G54.1 P1"),
        ("tormach", "G54.1 P3", "G54.1 P3"),
        ("linuxcnc", "G59.3", "G59.3"),
        ("grblhal", "G59.1", "G59.1"),
        ("grbl", "G59", "G59"),
    ] {
        // In the offset, X90 is at 110 on the machine.
        let program = format!("{head}{code}\nG0 X90. Y0.\nM30\n");
        let given = format!("{name}=20,0");
        let o = run(control, &program, &["G54=0,0", &given]);
        assert_eq!(found(&o), [("travel", 7)], "{control} {code}");
        assert_eq!(by_position(&o), ["G54", name], "{control} {code}");
        let o = run(control, &program, &["G54=0,0"]);
        assert_eq!(found(&o), [("travel-work-offset", 7)], "{control} {code}");
        assert_eq!(by_position(&o), ["G54"], "{control} {code}");
    }
}

#[test]
fn haas_g154_and_g110_are_refused_not_taken_as_g54() {
    let head = "G21 G90 G17 G54\nT1 M6\nS5000 M3\nG0 X0. Y0.\nG0 Z5.\n";
    for code in ["G154 P1", "G110"] {
        let program = format!("{head}{code}\nG0 X90. Y0.\nM30\n");
        let o = run("haas", &program, &["G54=0,0"]);
        assert!(!o.report.pass, "{code}");
        let refused = o.report.issues.iter().any(|i| {
            i.line == 6 && i.severity == Severity::Error && i.rule == "code-not-interpreted"
        });
        assert!(refused, "{code}: {:?}", o.report.issues);
    }
}

/// The arc of the PR 89 triage: on the machine it goes from (0, 30) to (90, 30) with R45 and
/// reaches Y-15, past the limit. Its start is a position of H1 and its end one of H2: refused.
#[test]
fn okuma_arc_first_after_a_work_offset_change_is_refused() {
    let offsets = ["G15 H1=0,30", "G15 H2=80,30"];
    let head = "G21 G90 G17\nT1 M6\nG56 H1\nM3 S1000\nG15 H1\nG0 X0. Y0. Z5.\n";
    // (the lines from the change of work offset to the arc, the line of the arc)
    for (change, line) in [
        ("G15 H2\nG3 X10. Y0. R45. F100\n", 8),
        ("G16 H2 G3 X10. Y0. R45. F100\n", 7),
    ] {
        let program = format!("{head}{change}G0 X10. Y0.\nM2\n");
        let o = run("okuma", &program, &offsets);
        assert!(!o.report.pass, "{change}: {:?}", o.report.issues);
        assert_eq!(arc_errors(&o), [line], "{change}: {:?}", o.report.issues);
    }
    // A move in H2 before the arc gives its start in H2: nothing to refuse.
    let program = format!("{head}G15 H2\nG0 X0. Y0.\nG3 X10. Y0. R45. F100\nG0 X10. Y0.\nM2\n");
    let o = run("okuma", &program, &offsets);
    assert!(arc_errors(&o).is_empty(), "{:?}", o.report.issues);
}
