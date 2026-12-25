//! The words of a canned cycle that take the tool past the travel (#120): an R alone, an R in G91
//! that counts from where the tool is, and the shift at the bottom of a bore. Provenance: our own
//! programs, with levels known by hand; the pages of the facts are in `src/cycle_level.rs`.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;
use gcode_sim::{Outcome, StockSpec};

const LIMITS: &str = "0,0,0,100,100,100";
const FIVE: [&str; 5] = ["fanuc", "haas", "linuxcnc", "tormach", "centroid"];
const NONE: [usize; 0] = [];

/// `body` from line 4 on, over a thin stock; `limits` and `offsets` as on the command line.
fn on(control: &str, body: &str, limits: &str, offsets: &[&str]) -> Outcome {
    let offsets: Vec<String> = offsets.iter().map(|s| s.to_string()).collect();
    let with_z = offsets.iter().any(|o| o.matches(',').count() == 2);
    let lengths: Vec<String> = with_z.then(|| "T1=0".to_string()).into_iter().collect();
    let mut cfg = config(control);
    cfg.stock = StockSpec::Size([40.0, 40.0, 0.5]);
    cfg.travel = Travel::parse(Some(limits), &offsets, &lengths).unwrap();
    let text = format!("G21 G90 G17 G54\nT1 M6\nM3 S1000 F100.\n{body}\nG80\nM30\n");
    gcode_sim::run(&text, "t.nc", None, &cfg).unwrap()
}

fn run(control: &str, body: &str) -> Outcome {
    on(control, body, LIMITS, &["G54=0,0,0"])
}

fn lines(o: &Outcome, severity: Severity, rule: &str) -> Vec<usize> {
    let all = o.report.issues.iter();
    let found = all.filter(|i| i.severity == severity && i.rule == rule);
    found.map(|i| i.line).collect()
}

fn travel(o: &Outcome) -> Vec<usize> {
    lines(o, Severity::Error, "travel")
}

/// The highest Z that a move of the line ends at.
fn highest(o: &Outcome, line: usize) -> f64 {
    let moves = o.program.moves.iter().filter(|m| m.line == line);
    moves.map(|m| m.to[2]).fold(f64::MIN, f64::max)
}

fn lowest(o: &Outcome, line: usize) -> f64 {
    let moves = o.program.moves.iter().filter(|m| m.line == line);
    moves.map(|m| m.to[2]).fold(f64::MAX, f64::min)
}

#[test]
fn an_r_alone_over_the_travel_never_passes() {
    let start = "G0 X0. Y0. Z5.\nG99 G81 X1. Z1. R2.\nR110.";
    for control in FIVE {
        // The control drills there (FANUC), or it stops or may drill: then the block is the error.
        let o = run(control, start);
        let rule = match control {
            "fanuc" => "travel",
            _ => "cycle-no-axis",
        };
        assert_eq!(lines(&o, Severity::Error, rule), [6], "{control}");
        // The next hole has the new R on each of them.
        let o = run(control, &format!("{start}\nX2."));
        assert!(travel(&o).contains(&7), "{control}: {:?}", o.report.issues);
        assert_eq!(
            travel(&run(control, &start.replace("R110.", "X2. R110."))),
            [6]
        );
    }
}

/// Up 20 mm from Z50 with each block: R is at 70, 90 and 110 where it counts from the last one.
const CLIMB: &str = "G0 X0. Y0. Z50.\nG91 G99 G81 X1. Y0. Z-10. R20.\nX1.\nX1.\nG90";

#[test]
fn an_incremental_r_counts_from_where_the_tool_is_on_linuxcnc_and_pathpilot() {
    for control in ["linuxcnc", "tormach"] {
        // G98 goes back to R too, because it is above the first Z.
        for body in [CLIMB.to_string(), CLIMB.replace("G99", "G98")] {
            let o = run(control, &body);
            assert_eq!([5, 6, 7].map(|l| highest(&o, l)), [70.0, 90.0, 110.0]);
            assert_eq!([5, 6, 7].map(|l| lowest(&o, l)), [60.0, 80.0, 100.0]);
            assert_eq!(travel(&o), [7], "{control} {body}");
        }
        // G98 with R under the first Z: each block starts there again.
        let o = run(
            control,
            &CLIMB.replace("G99", "G98").replace("R20.", "R-20."),
        );
        assert_eq!([5, 6, 7].map(|l| lowest(&o, l)), [20.0; 3], "{control}");
        // The repeats of one block keep its R.
        let o = run(control, &CLIMB.replace("R20.\nX1.\nX1.", "R20. L4"));
        assert_eq!((highest(&o, 5), travel(&o)), (70.0, vec![]), "{control}");
        // By size: from Z50 to 110 and down to 5 on line 8.
        let o = on(control, &format!("{CLIMB} G0 Z5."), "100,100,100", &[]);
        assert_eq!(travel(&o), [8], "{control}");
    }
}

#[test]
fn an_incremental_r_counts_from_the_first_level_on_fanuc_and_centroid() {
    for control in ["fanuc", "centroid"] {
        let o = run(control, CLIMB);
        assert_eq!([5, 6, 7].map(|l| highest(&o, l)), [70.0; 3], "{control}");
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
    }
}

#[test]
fn an_incremental_r0_is_the_level_where_the_tool_is() {
    // Up 3 mm from Z0, and then R0: the second row is drilled at the level of the first one.
    let body = "G0 X0. Y0. Z0.\nG91 G81 X2. Y0. Z-1. R3. L3\nX0. Y2. R0. L2\nG90";
    for control in ["linuxcnc", "tormach"] {
        let o = on(control, body, "200,200,200", &[]);
        assert_eq!([5, 6].map(|l| lowest(&o, l)), [2.0; 2], "{control}");
        assert_eq!(highest(&o, 6), 3.0, "{control}");
    }
}

#[test]
fn the_level_of_an_incremental_cycle_keeps_its_work_offset() {
    // R2 in G55 is at 72 on the machine; 20 more is 92, and 40 more is 112.
    let body = |r: &str| {
        format!("G0 X0. Y0. Z10.\nG55 G99 G81 X1. Y0. Z1. R2.\nG91 X1. Y0. Z-1. R{r}\nG98 X1.\nG90")
    };
    for control in ["linuxcnc", "tormach"] {
        let at = |r: &str| on(control, &body(r), LIMITS, &["G54=0,0,0", "G55=0,0,70"]);
        assert_eq!(travel(&at("10.")), NONE, "{control}");
        assert_eq!(travel(&at("20.")), [7], "{control}");
        assert_eq!(travel(&at("40.")), [6, 7], "{control}");
    }
}

#[test]
fn an_incremental_r_with_no_fact_is_a_warning_and_both_readings_are_checked() {
    let doubt = |o: &Outcome| lines(o, Severity::Warning, "travel");
    // On line 5 the cycle starts below R, which is doubtful on grblHAL (#166).
    for (control, cycle) in [("haas", &[6][..]), ("grblhal", &[5, 6])] {
        let o = run(control, CLIMB);
        assert_eq!(lines(&o, Severity::Warning, "cycle"), cycle, "{control}");
        assert_eq!(doubt(&o), [7], "{control}: {:?}", o.report.issues);
        assert!(o.report.pass, "{control}");
        // Inside the travel in both readings.
        let o = run(control, &CLIMB.replace("R20.", "R10."));
        assert_eq!(lines(&o, Severity::Warning, "cycle"), cycle, "{control}");
        assert_eq!(doubt(&o), NONE, "{control}");
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        // Down: 30, 10 and -10, and the holes 10 deeper.
        let o = run(control, &CLIMB.replace("R20.", "R-20."));
        assert_eq!(doubt(&o), [7], "{control}");
        // By size.
        let o = on(control, &format!("{CLIMB} G0 Z5."), "100,100,100", &[]);
        assert_eq!(doubt(&o), [7], "{control}");
        // An ordinary row of holes at one level: right in the first reading, so never an error.
        let row = "G0 X-300. Y-200. Z50.\nG91 G99 G81 X10. Y0. Z-13. R-47.\nX10.\nX10.\nX10.\nG90";
        let o = on(control, row, "-762,-406,-508,0,0,0", &["G54=0,0,-400"]);
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        assert_eq!(doubt(&o), [8], "{control}");
        assert_eq!([5, 8].map(|l| lowest(&o, l)), [-10.0; 2], "{control}");
        // A limit that the first reading passes is an error still.
        let o = run(control, &CLIMB.replace("R20.", "R60."));
        assert!(travel(&o).contains(&5), "{control}");
    }
    // One reading only: one block, a G98 to the first Z, and levels in G90.
    for body in [
        "G0 X0. Y0. Z50.\nG91 G99 G81 X1. Y0. Z-10. R20. L3\nG90".to_string(),
        CLIMB.replace("G99", "G98"),
        "G0 X0. Y0. Z50.\nG99 G81 X1. Y0. Z10. R20.\nX2.\nG91 X1. L3\nG90".to_string(),
    ] {
        let o = run("haas", &body);
        assert_eq!(lines(&o, Severity::Warning, "cycle"), NONE, "{body}");
        assert!(o.report.pass, "{body}: {:?}", o.report.issues);
    }
}

fn bore(at: &str, words: &str) -> String {
    format!("G0 X50. Y50. Z5.\nG99 G76 {at} Z1. R2. P1000 {words}")
}

#[test]
fn the_shift_of_a_bore_past_the_travel_is_an_error() {
    for control in ["fanuc", "haas", "centroid", "mazak"] {
        // The direction is in a setting, so each side counts.
        for at in ["X99.5 Y50.", "X0.5 Y50.", "X50. Y99.5", "X50. Y0.5"] {
            let o = run(control, &bore(at, "Q1."));
            assert_eq!(travel(&o), [5], "{control} {at}: {:?}", o.report.issues);
            assert_eq!(travel(&run(control, &bore(at, "Q0.4"))), NONE, "{control}");
        }
        let o = run(control, &bore("X50. Y50.", "Q1."));
        assert_eq!(travel(&o), NONE, "{control}");
        // The Q stays for the next hole, and the sign of it does not count.
        let next = format!("{}\nX99.5", bore("X50. Y50.", "Q-1."));
        assert_eq!(travel(&run(control, &next)), [6], "{control}");
        // By size: holes 99.5 mm apart, and 1 mm of shift.
        let wide = format!("{}\nX-49.5", bore("X50. Y50.", "Q1."));
        let o = on(control, &wide, "100,100,100", &[]);
        assert_eq!(travel(&o).len(), 2, "{control}");
        let o = on(control, &wide, "101,101,101", &[]);
        assert_eq!(travel(&o), NONE, "{control}");
    }
}

#[test]
fn i_and_j_of_a_haas_bore_have_a_direction() {
    for (at, words, past) in [
        ("X99.5 Y50.", "I1.", true),
        ("X99.5 Y50.", "I-1.", false),
        ("X99.5 Y50.", "J1.", false),
        ("X50. Y0.5", "J-1.", true),
        ("X50. Y0.5", "I1. J0.4", false),
    ] {
        let o = run("haas", &bore(at, words));
        assert_eq!(!travel(&o).is_empty(), past, "{at} {words}");
        assert_eq!(o.report.pass, !past, "{at} {words}: {:?}", o.report.issues);
    }
    // Under a rotation no fact says if I turns too.
    let turned = format!(
        "G68 X50. Y50. R0.\n{}\nG80\nG69",
        bore("X99.5 Y50.", "I-1.")
    );
    assert_eq!(travel(&run("haas", &turned)), [6]);
}

#[test]
fn a_shift_in_a_block_of_its_own() {
    let body = format!("{}\nQ1.\nX99.5", bore("X50. Y50.", "Q0.1"));
    // FANUC stores Q only in a block that drills (B-64694EN-2/01 p.47).
    assert_eq!(travel(&run("fanuc", &body)), NONE);
    for control in ["haas", "centroid", "mazak"] {
        assert_eq!(travel(&run(control, &body)), [7], "{control}");
    }
    let body = body.replace("\nQ1.\n", "\nI1.\n");
    assert_eq!(travel(&run("haas", &body)), [7]);
    // A Q of a peck, before the bore in the same row of cycles, is the Q of the bore (p.47).
    let peck = "G0 X50. Y50. Z5.\nG99 G83 X50. Z1. R2. Q1.\nG76 X99.5 P1000";
    assert_eq!(travel(&run("fanuc", peck)), [6]);
    assert_eq!(
        travel(&run("fanuc", &peck.replace("G76", "G80\nG76"))),
        NONE
    );
}

#[test]
fn haas_setting_52_is_named_when_a_travel_is_given() {
    let note = |body: &str| lines(&run("haas", body), Severity::Note, "travel-setting");
    let peck = |c: &str| format!("G0 X0. Y0. Z5.\nG99 {c} X1. Z1. R2.\nX2.");
    assert_eq!(note(&peck("G83 Q1.")), [5]);
    assert_eq!(note(&peck("G73 Q1. K3.")), [5]);
    assert_eq!(note(&peck("G73 Q1.")), NONE);
    assert_eq!(note(&peck("G81")), NONE);
    let o = run("fanuc", &peck("G83 Q1."));
    assert_eq!(lines(&o, Severity::Note, "travel-setting"), NONE);
    // It says something about the travel only.
    let text = format!(
        "G21 G90 G17\nT1 M6\nM3 S1000 F100.\n{}\nG80\nM30\n",
        peck("G83 Q1.")
    );
    let o = common::run("haas", &text, None);
    assert_eq!(lines(&o, Severity::Note, "travel-setting"), NONE);
}

/// Q, I or J without a decimal point: the smallest unit gives the error, whole units a warning.
#[test]
fn a_shift_without_a_decimal_point_is_no_error_in_whole_units() {
    let doubt = |o: &Outcome| lines(o, Severity::Warning, "travel").len();
    for control in ["fanuc", "haas", "mazak"] {
        let o = run(control, &bore("X50. Y50.", "Q500"));
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        assert_eq!(doubt(&o), 4, "{control}");
        let mut said = o.report.issues.iter().filter(|i| i.rule == "travel");
        assert!(said.all(|i| i.text.contains("decimal point")), "{control}");
        // By size.
        let o = on(control, &bore("X50. Y50.", "Q500"), "762,406,508", &[]);
        assert!(o.report.pass && doubt(&o) > 0, "{control}");
        // 0.5 mm is past the limit at 99.6, and the warning does not hide it.
        let o = run(control, &bore("X99.6 Y50.", "Q500"));
        assert_eq!(travel(&o), [5], "{control}");
        assert_eq!(doubt(&run(control, &bore("X50. Y50.", "Q3"))), 0);
        assert_eq!(doubt(&run(control, &bore("X99. Y50.", "Q3"))), 1);
    }
    // Whole units are the rule on Centroid.
    let o = run("centroid", &bore("X50. Y50.", "Q500"));
    assert_eq!((travel(&o).len(), doubt(&o)), (4, 0));
    let o = run("haas", &bore("X50. Y50.", "I500"));
    assert!(o.report.pass && doubt(&o) > 0, "{:?}", o.report.issues);
}

#[test]
fn a_q_that_may_still_be_in_force_is_a_warning() {
    let doubt = |o: &Outcome| lines(o, Severity::Warning, "travel");
    // Haas: I and J count without a Q, and no fact says if an earlier Q counts then.
    let body = format!("{}\nX99.8 I-0.5\nX99.7 I-0.4", bore("X50. Y50.", "Q1."));
    let o = run("haas", &body);
    assert_eq!((travel(&o), doubt(&o)), (vec![], vec![6]));
    // FANUC: K0 stores the data (p.40), but Q is stored only in a block that drills (p.47).
    let body = format!("{}\nX99.5", bore("X50. Y50.", "Q1. K0"));
    let o = run("fanuc", &body);
    assert_eq!((travel(&o), doubt(&o)), (vec![], vec![6]));
    // A Q in a block that drills ends the doubt.
    let o = run("fanuc", &format!("{body} Q0.1"));
    assert_eq!((travel(&o), doubt(&o)), (vec![], vec![]));
}

#[test]
fn a_back_bore_is_refused() {
    let back = "G0 X50. Y50. Z30.\nG98 G87 X98. Y50. Z20. R10. Q3. P1000";
    let o = run("fanuc", back);
    assert_eq!(lines(&o, Severity::Error, "cycle"), [5]);
}
