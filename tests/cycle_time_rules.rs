//! The cycle time (#21) where a control has a rule of its own: an F with no decimal point, the way
//! out of a tapped hole, the second pause of rigid tapping, and the row that a dwell goes to.
//! Provenance: our own hand-written programs; the rules are ncfacts claims (pages in `src/pace.rs`
//! and `src/pace_rules.rs`).

mod common;

use common::run;
use gcode_sim::cycle_time::{CycleTime, Machine, Split, cycle_time};
use gcode_sim::operations::operations;

fn time(control: &str, text: &str) -> CycleTime {
    let o = run(control, text, None);
    let (ops, _) = operations(text, &o.program, usize::MAX);
    let (met, errors) = (&o.report.run.met, o.report.errors);
    cycle_time(&o.program, met, &ops, &Machine::default(), errors)
}

#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "{got} s, not {want} s");
}

fn feed(t: &Split) -> f64 {
    t.cutting_s + t.air_s + t.feed_no_shape_s
}

/// The start of the note about `what` (its count and first line), if there is one.
fn note(t: &CycleTime, what: &str) -> Option<String> {
    let note = t.notes.iter().find(|n| n.starts_with(what))?;
    note.split_once(". ").map(|(head, _)| head.to_string())
}

const START: &str = "G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z5.\n";
const WHOLE: &str = "Feed moves whose F has no decimal point";

#[test]
fn an_f_with_no_decimal_point_is_said_where_a_setting_decides_its_unit() {
    let of = |control: &str, f: &str| note(&time(control, &format!("{START}{f}\nM30\n")), WHOLE);
    let said = Some(format!("{WHOLE}: 1, the first at line 5"));
    for control in ["haas", "mazak"] {
        assert_eq!(of(control, "G1 X30. F600"), said, "{control}");
        assert_eq!(of(control, "G1 X30. F600."), None, "{control}");
    }
    // FANUC counts it in 1 mm/min, but in 0.01 mm a turn.
    assert_eq!(of("fanuc", "G1 X30. F600"), None);
    assert_eq!(of("fanuc", "G95 G1 X30. F1"), said);
    assert_eq!(of("fanuc", "G95 G1 X30. F0.1"), None);
    let inch = "G20 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-2. Y0. Z1.\nG1 X-1. F10\nM30\n";
    assert_eq!(note(&time("fanuc", inch), WHOLE), said);
    // The controls that read a whole number as one.
    for control in [
        "linuxcnc", "tormach", "centroid", "grblhal", "mach3", "mach4",
    ] {
        assert_eq!(of(control, "G1 X30. F600"), None, "{control}");
    }
    // The F stays in force, and each move with it is counted.
    let text = format!("{START}G1 X30. F600\nX-30.\nX30. F600.\nM30\n");
    let t = time("haas", &text);
    let two = Some(format!("{WHOLE}: 2, the first at line 5"));
    assert_eq!(note(&t, WHOLE), two);
    near(feed(&t.total), 18.0);
}

#[test]
fn okuma_numbers_with_no_decimal_point_are_said() {
    let okuma = |f: &str, dwell: &str| {
        let head = "G21 G90 G17 G94\nG15 H1\nT1 M6\nG56 H1\nS1000 M3\nG0 X-30. Y0. Z5.\n";
        let t = time("okuma", &format!("{head}G1 X30. {f}\nG4 {dwell}\nM2\n"));
        near(t.total.dwell_s, 2.0);
        let dwells = note(&t, "Dwells whose time has no decimal point");
        (note(&t, WHOLE).is_some(), dwells.is_some())
    };
    assert_eq!(okuma("F600.", "F2."), (false, false));
    assert_eq!(okuma("F600", "F2."), (true, false));
    assert_eq!(okuma("F600.", "P2"), (false, true));
}

const OUT: &str = "Tapped holes whose way out can be faster";

/// Holes from R2 to Z-4 at 1 mm a turn and 300 turns/min: 1.2 s down.
fn tapped(control: &str, holes: &str) -> CycleTime {
    let head = "G21 G90 G17 G94\nT1 M6\nS300 M3\nG0 X0. Y0. Z5.\n";
    time(control, &format!("{head}{holes}\nG80\nM30\n"))
}

#[test]
fn the_j_of_a_haas_tapping_cycle_is_the_speed_of_the_way_out() {
    for g in ["G84", "G74"] {
        let t = tapped("haas", &format!("{g} X0. Y0. Z-4. R2. J2 F300."));
        near(feed(&t.total), 1.2 + 0.6);
        assert_eq!(note(&t, OUT), None);
    }
    // With no J, a setting decides: taken at the tapping speed, and said.
    let t = tapped("haas", "G84 X0. Y0. Z-4. R2. F300.");
    near(feed(&t.total), 2.4);
    let at = |line: usize| Some(format!("{OUT}: 1, the first at line {line}"));
    assert_eq!(note(&t, OUT), at(5));
    // The J is kept for the next hole, as its Z and R are, but no fact says so.
    let t = tapped("haas", "G84 X0. Y0. Z-4. R2. J2 F300.\nX9.");
    near(feed(&t.total), 3.6);
    assert_eq!(note(&t, OUT), at(6));
    // One out of range is not read.
    let t = tapped("haas", "G84 X0. Y0. Z-4. R2. J20 F300.");
    near(feed(&t.total), 2.4);
    assert_eq!(note(&t, OUT), at(5));
}

#[test]
fn the_j_of_fanuc_rigid_tapping_is_said() {
    let t = tapped("fanuc", "M29 S300\nG84 X0. Y0. Z-4. R2. J600 F300.");
    near(feed(&t.total), 2.4);
    assert!(note(&t, OUT).is_some());
    let t = tapped("fanuc", "M29 S300\nG84 X0. Y0. Z-4. R2. F300.");
    assert_eq!(note(&t, OUT), None);
}

#[test]
fn the_j_of_another_cycle_is_not_one_of_tapping() {
    let text = "G83 X0. Y0. Z-4. R2. Q1. J2 F300.\nG84 X9. Y0. Z-4. R2. F300.";
    let t = tapped("haas", text);
    // 6 mm of drilling, then 6 mm in and 6 mm out.
    near(feed(&t.total), 1.2 + 2.4);
    assert!(note(&t, OUT).is_some());
}

#[test]
fn rigid_tapping_on_fanuc_pauses_at_the_bottom_and_at_r() {
    for g in ["G84", "G74"] {
        let hole = format!("{g} X0. Y0. Z-4. R2. P1000 F300.");
        let rigid = tapped("fanuc", &format!("M29 S300\n{hole}"));
        near(rigid.total.dwell_s, 2.0);
        near(tapped("fanuc", &hole).total.dwell_s, 1.0);
    }
    // Only a tapping cycle does.
    let drilled = tapped("fanuc", "M29 S300\nG82 X0. Y0. Z-4. R2. P1000 F300.");
    near(drilled.total.dwell_s, 1.0);
}

#[test]
fn the_end_of_rigid_tapping_on_fanuc_ends_the_s_of_the_times_too() {
    // G80 clears the S (B-64694EN-2/01 p.80), so a feed for each turn has no time until the next.
    let of = |s: &str| {
        let hole = "M29 S300\nG84 X0. Y0. Z-4. R2. F300.\nG80";
        let text = format!("{hole}\nG95 {s} M3\nG1 X30. F1.");
        tapped("fanuc", &text)
    };
    let without = of("");
    near(feed(&without.total), 2.4);
    assert_eq!(without.feed_moves_without_time, 1);
    // 30 mm at 600 mm/min.
    let with = of("S600");
    near(feed(&with.total), 2.4 + 3.0);
    assert_eq!(with.feed_moves_without_time, 0);
}

/// The name and the dwells of each operation.
fn dwells(control: &str, text: &str) -> Vec<(String, f64)> {
    let t = time(control, text);
    let rows = t.by_operation.iter();
    rows.map(|r| (r.name.clone(), r.time.dwell_s)).collect()
}

fn left_right(left: f64, right: f64) -> Vec<(String, f64)> {
    vec![("Left".into(), left), ("Right".into(), right)]
}

#[test]
fn a_dwell_after_an_operation_comment_is_of_that_operation() {
    let text = "G21 G90 G17 G94\n(OPERATION: Left)\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z5.\nG1 X30. F600.\nG4 P2.\n(OPERATION: Right)\nG4 P5.\nG1 X-30.\nM30\n";
    assert_eq!(dwells("haas", text), left_right(2.0, 5.0));
    assert_eq!(dwells("linuxcnc", text), left_right(2.0, 5.0));
    // A dwell in a subprogram is of the operation that calls it: its own line is below both.
    let text = "O1\nG21 G90 G17 G94\n(OPERATION: Left)\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z5.\nG1 X30. F600.\nM98 P9\n(OPERATION: Right)\nM98 P9\nG1 X-30.\nM30\nO9\nG4 P2000\nM99\n";
    assert_eq!(dwells("fanuc", text), left_right(2.0, 2.0));
}

#[test]
fn on_grbl_with_no_t_the_dwells_are_of_tool_0_too() {
    let text =
        "G21 G90 G17 G94\nS1000 M3\nG0 X-30 Y0 Z5\nG4 P2\nG1 X30 F600\nG4 P1\nG1 X-30\nM30\n";
    let t = time("grbl", text);
    let tools: Vec<_> = t.by_tool.iter().map(|r| r.tool).collect();
    assert_eq!(tools, [Some(0)]);
    near(t.by_tool[0].time.dwell_s, 3.0);
    // The dwell at the end of an operation stays in it.
    let text = "G21 G90 G17 G94\nS1000 M3\n(OPERATION: Left)\nG0 X-30 Y0 Z5\nG1 X30 F600\nG4 P2\n(OPERATION: Right)\nG1 X-30\nM30\n";
    assert_eq!(dwells("grbl", text), left_right(2.0, 0.0));
}
