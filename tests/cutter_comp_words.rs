//! The words of the G40, G41 and G42 blocks (#1): the move that FANUC needs in them, I, J and K with
//! G40, the lead-in of PathPilot, and G17 after G41 in one block.
//! Provenance: programs and expected values written by us for these tests.

mod common;

use common::config;
use gcode_sim::Outcome;

/// T1 is a 6 mm flat end mill, over X0 Y0 at Z-1. The head has 6 lines.
const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F200.\nG1 F500.\n";

fn run(control: &str, body: &str) -> Outcome {
    let text = format!("{HEAD}{body}G0 Z5.\nM30\n");
    gcode_sim::run(&text, "test.nc", None, &config(control)).unwrap()
}

/// The `cutter-comp` errors: rule, line and text.
fn errors(o: &Outcome) -> Vec<(&'static str, usize, String)> {
    let found = o.report.issues.iter();
    let found = found.filter(|i| i.rule == "cutter-comp");
    found.map(|i| (i.rule, i.line, i.text.clone())).collect()
}

#[test]
fn each_block_that_the_control_does_not_take_is_one_error() {
    let on = "G41 D1 G1 X10. Y0.\nG1 Y10.\n";
    let (no_move, vector) = ("a move in X or Y in the block", "I, J or K with G40");
    let (group, z_only) = ("one modal group", "a move in Z only");
    let cases: [(&str, String, usize, &str); 13] = [
        // G40 with G41 or G42 in one block: one modal group.
        (
            "linuxcnc",
            "G41 D1 G40 G1 X10.\nG1 Y10.\nG40 X0.\n".into(),
            7,
            group,
        ),
        (
            "fanuc",
            "G40 G41 D1 G1 X10.\nG1 Y10.\nG40 X0.\n".into(),
            7,
            group,
        ),
        // A move in Z only before the lead-in, on a control that is not FANUC.
        (
            "linuxcnc",
            "G41 D1 G1 Z-2.\nX10.\nY10.\nG40 X0.\n".into(),
            7,
            z_only,
        ),
        ("fanuc", format!("{on}G40 G1 X0. I0. J1.\n"), 9, vector),
        ("fanuc", format!("{on}G40 I0. J1.\nG1 X0.\n"), 9, vector),
        ("linuxcnc", format!("{on}G40\nG1 X0. I1.\n"), 10, vector),
        (
            "fanuc",
            "G41 D1\nG1 X10.\nG1 Y10.\nG40 X0.\n".into(),
            7,
            no_move,
        ),
        ("fanuc", format!("{on}G40\nG1 X0.\n"), 9, no_move),
        (
            "fanuc",
            "G41 D1 G1 Z-2.\nX10.\nY10.\nG40 X0.\n".into(),
            7,
            no_move,
        ),
        (
            "fanuc",
            "G41 D1 G4 X1.\nG1 X10.\nY10.\nG40 X0.\n".into(),
            7,
            no_move,
        ),
        (
            "tormach",
            "G41 D1 G0 X10.\nG1 Y10.\nG40 X0.\n".into(),
            7,
            "PathPilot needs G1",
        ),
        (
            "tormach",
            "G41 D1 G1 X3.\nG1 Y10.\nG40 X-7.\n".into(),
            7,
            "not longer than the tool radius",
        ),
        (
            "linuxcnc",
            "G41 D1 G1 X2.9\nG1 Y10.\nG40 X-7.\n".into(),
            7,
            "shorter than the tool radius",
        ),
    ];
    for (control, body, line, text) in cases {
        let o = run(control, &body);
        let found = errors(&o);
        assert_eq!(found.len(), 1, "{control} {body}: {found:?}");
        assert_eq!((found[0].0, found[0].1), ("cutter-comp", line), "{body}");
        assert!(found[0].2.contains(text), "{control} {body}: {found:?}");
        assert!(!o.report.pass, "{body}");
    }
}

#[test]
fn the_blocks_near_those_are_followed() {
    // A round pocket of 20 mm; the lead-in and the lead-out are on X.
    let pocket = "G41 D1 G1 X10. Y0.\nG3 I-10.\nG40 G1 X0. Y0.\n";
    let first = run("linuxcnc", pocket);
    for control in ["linuxcnc", "tormach", "fanuc"] {
        let o = run(control, pocket);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        assert_eq!(o.dexel.h, first.dexel.h, "{control}");
    }
    // The wall is on the programmed circle.
    assert_eq!(common::h(&first.dexel, 9.95, 0.05), -1.0);
    assert_eq!(common::h(&first.dexel, 10.05, 0.05), 0.0);
    // LinuxCNC takes a lead-in as long as the radius, G41 and G40 with no move, and a rapid.
    for body in [
        "G41 D1 G1 X3.\nG1 Y10.\nG40 X-7.\n",
        "G41 D1\nG1 X10.\nG1 Y10.\nG40\nG1 X0.\n",
        "G41 D1 G0 X10.\nG1 Y10.\nG40 G1 X0.\n",
    ] {
        assert_eq!(errors(&run("linuxcnc", body)), vec![], "{body}");
    }
    // The safe start line of FANUC: no offset is on, so G40 needs no move.
    assert_eq!(errors(&run("fanuc", "G17 G40 G49 G80\n")), vec![]);
}

/// Two codes of the compensation group in one block run neither of them, so the stock is that of
/// the programmed path (LinuxCNC p.920; FANUC would keep the last, FANUC America training p.115).
#[test]
fn a_block_with_two_compensation_codes_runs_neither() {
    let tail = "G1 Y10.\nG40 G1 X0. Y0.\n";
    let clash = run("linuxcnc", &format!("G41 D1 G40 G1 X10. Y0.\n{tail}"));
    let plain = run("linuxcnc", &format!("G1 X10. Y0.\n{tail}"));
    assert_eq!(clash.dexel.h, plain.dexel.h);
    assert_eq!(errors(&plain), vec![]);
}

#[test]
fn the_plane_of_a_block_is_set_before_its_g41() {
    let contour = "X10.\nG1 Y10.\nG1 X-10.\nG40 G1 X-10. Y0.\n";
    let first = run("linuxcnc", &format!("G18\nG17 G41 D1 G1 {contour}"));
    let last = run("linuxcnc", &format!("G18\nG41 D1 G17 G1 {contour}"));
    assert_eq!((errors(&first), errors(&last)), (vec![], vec![]));
    assert_eq!(first.dexel.h, last.dexel.h);
    // The other way round, G18 holds for the G41 before it.
    let o = run("linuxcnc", &format!("G41 D1 G18 G1 {contour}"));
    assert_eq!(errors(&o).len(), 1);
    assert!(errors(&o)[0].2.contains("G17 only"));
}
