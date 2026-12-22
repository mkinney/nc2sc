//! Cutter compensation (G41/G42 in G17, #1): each contour once with compensation on the
//! programmed wall and once as the tool-centre path offset by hand; the two stocks must match
//! within one grid cell. Then each case that is not followed: one `cutter-comp` error, no panic.
//! Provenance: programs and expected values written by us for these tests.

mod common;

use common::{config, h};
use gcode_sim::dexel::Dexel;
use gcode_sim::{Outcome, tools};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 Z5\n";

fn run_with(control: &str, table: &str, body: &str) -> Outcome {
    let mut cfg = config(control);
    cfg.tools = tools::parse_table(table).unwrap();
    gcode_sim::run(&format!("{HEAD}{body}"), "test.nc", None, &cfg).unwrap()
}

/// On LinuxCNC with T1, a 6 mm flat end mill.
fn run(body: &str) -> Outcome {
    run_with("linuxcnc", common::TABLE, body)
}

/// The `cutter-comp` errors: line and text.
fn refused(o: &Outcome) -> Vec<(usize, String)> {
    let found = o.report.issues.iter().filter(|i| i.rule == "cutter-comp");
    found.map(|i| (i.line, i.text.clone())).collect()
}

/// The columns of `a` that are not as high as some column of `b` at most one cell away.
fn off_by_more_than_a_cell(a: &Dexel, b: &Dexel) -> usize {
    assert_eq!((a.nx, a.ny), (b.nx, b.ny));
    let mut off = 0;
    for j in 0..a.ny {
        for i in 0..a.nx {
            let (mut lo, mut hi) = (f64::MAX, f64::MIN);
            for jj in j.saturating_sub(1)..=(j + 1).min(a.ny - 1) {
                for ii in i.saturating_sub(1)..=(i + 1).min(a.nx - 1) {
                    lo = lo.min(b.h[jj * b.nx + ii]);
                    hi = hi.max(b.h[jj * b.nx + ii]);
                }
            }
            let v = a.h[j * a.nx + i];
            if v < lo - 1e-9 || v > hi + 1e-9 {
                off += 1;
            }
        }
    }
    off
}

/// Both runs are free of errors and their stocks match within one grid cell, each way.
fn same_stock(comp: &Outcome, by_hand: &Outcome) {
    for o in [comp, by_hand] {
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        assert!(o.report.run.removed_mm3 > 100.0);
    }
    assert_eq!(off_by_more_than_a_cell(&comp.dexel, &by_hand.dexel), 0);
    assert_eq!(off_by_more_than_a_cell(&by_hand.dexel, &comp.dexel), 0);
}

/// The program without its compensation codes: the tool centre on the programmed wall.
fn uncompensated(body: &str) -> String {
    body.replace("G41 D1 ", "").replace("G40 ", "")
}

// A 16 x 16 boss, climb milled clockwise with the tool on the left.
const BOSS: &str = "G0 X-16 Y-16\nG1 Z-3 F200\nG41 D1 G1 X-8 Y-12 F500\nG1 Y8\nG1 X8\nG1 Y-8\nG1 X-12\nG40 G1 X-16 Y-16\nG0 Z5\nM30\n";

#[test]
fn a_rectangle_with_g41_is_the_hand_offset_path() {
    let comp = run(BOSS);
    // The tool centre: 3 mm outside each wall, and a quarter circle about each corner.
    let by_hand = run(
        "G0 X-16 Y-16\nG1 Z-3 F200\nG1 X-11 Y-12 F500\nG1 Y8\nG2 X-8 Y11 I3 J0\nG1 X8\nG2 X11 Y8 I0 J-3\nG1 Y-8\nG2 X8 Y-11 I-3 J0\nG1 X-12\nG1 X-16 Y-16\nG0 Z5\nM30\n",
    );
    same_stock(&comp, &by_hand);
    let d = &comp.dexel;
    // The walls are on the programmed rectangle, and the cut is one tool diameter wide.
    for (cut, kept) in [
        (-8.05, -7.95),
        (-13.95, -14.05),
        (8.05, 7.95),
        (13.95, 14.05),
    ] {
        assert_eq!((h(d, cut, 0.05), h(d, kept, 0.05)), (-3.0, 0.0));
        assert_eq!((h(d, 0.05, cut), h(d, 0.05, kept)), (-3.0, 0.0));
    }
    // An outside corner stays sharp: the tool goes around it.
    assert_eq!((h(d, 7.95, 7.95), h(d, 8.05, 8.05)), (0.0, -3.0));
    // The comparison finds a path that is off by the radius.
    let programmed = run(&uncompensated(BOSS));
    assert!(off_by_more_than_a_cell(&programmed.dexel, &comp.dexel) > 1000);
}

#[test]
fn g42_is_the_other_side() {
    // The same boss the other way round (conventional): counter-clockwise, tool on the right.
    let comp = run(
        "G0 X-16 Y-16\nG1 Z-3 F200\nG42 D1 G1 X-12 Y-8 F500\nG1 X8\nG1 Y8\nG1 X-8\nG1 Y-12\nG40 G1 X-16 Y-16\nG0 Z5\nM30\n",
    );
    let by_hand = run(
        "G0 X-16 Y-16\nG1 Z-3 F200\nG1 X-12 Y-11 F500\nG1 X8\nG3 X11 Y-8 I0 J3\nG1 Y8\nG3 X8 Y11 I-3 J0\nG1 X-8\nG3 X-11 Y8 I0 J-3\nG1 Y-12\nG1 X-16 Y-16\nG0 Z5\nM30\n",
    );
    same_stock(&comp, &by_hand);
    assert_eq!(h(&comp.dexel, -8.05, 0.05), -3.0);
    assert_eq!(h(&comp.dexel, -7.95, 0.05), 0.0);
}

// A round pocket of 20 mm, climb milled counter-clockwise with the tool on the left.
const POCKET: &str =
    "G0 X0 Y0\nG1 Z-2 F200\nG41 D1 G1 X10 Y0 F500\nG3 I-10\nG40 G1 X0 Y0\nG0 Z5\nM30\n";

#[test]
fn a_round_pocket_with_g41_is_the_hand_offset_path() {
    let comp = run(POCKET);
    let by_hand = run("G0 X0 Y0\nG1 Z-2 F200\nG1 X7 Y0 F500\nG3 I-7\nG1 X0 Y0\nG0 Z5\nM30\n");
    same_stock(&comp, &by_hand);
    let d = &comp.dexel;
    assert_eq!((h(d, 9.95, 0.05), h(d, 10.05, 0.05)), (-2.0, 0.0));
    assert_eq!((h(d, 0.05, -9.95), h(d, 0.05, -10.05)), (-2.0, 0.0));
    let programmed = run(&uncompensated(POCKET));
    assert!(off_by_more_than_a_cell(&programmed.dexel, &comp.dexel) > 1000);
}

#[test]
fn inside_corners_end_where_the_offsets_cross() {
    // A 20 x 20 pocket, counter-clockwise: the tool centre runs on the 14 x 14 square.
    let comp = run(
        "G0 X0 Y0\nG1 Z-2 F200\nG41 D1 G1 X10 Y0 F500\nG1 Y10\nG1 X-10\nG1 Y-10\nG1 X10\nG1 Y0\nG40 G1 X0 Y0\nG0 Z5\nM30\n",
    );
    let by_hand = run(
        "G0 X0 Y0\nG1 Z-2 F200\nG1 X7 Y0 F500\nG1 Y7\nG1 X-7\nG1 Y-7\nG1 X7\nG1 Y0\nG1 X0 Y0\nG0 Z5\nM30\n",
    );
    same_stock(&comp, &by_hand);
    // The corner keeps what a 3 mm radius cannot reach, and the walls are not gouged.
    let d = &comp.dexel;
    assert_eq!((h(d, 9.85, 9.85), h(d, 9.95, 0.05)), (0.0, -2.0));
    assert_eq!((h(d, 10.05, 0.05), h(d, 0.05, 10.05)), (0.0, 0.0));
    // A half disc of radius 12: the line and the arc meet at two inside corners.
    let comp = run(
        "G0 X7 Y0\nG1 Z-2 F200\nG41 D1 G1 X0 Y0 F500\nG1 Y-12\nG3 X0 Y12 I0 J12\nG1 Y0\nG40 G1 X7 Y0\nG0 Z5\nM30\n",
    );
    let by_hand = run(
        "G0 X7 Y0\nG1 Z-2 F200\nG1 X3 Y0 F500\nG1 Y-8.485281\nG3 X3 Y8.485281 I-3 J8.485281\nG1 Y0\nG1 X7 Y0\nG0 Z5\nM30\n",
    );
    same_stock(&comp, &by_hand);
    assert_eq!(h(&comp.dexel, -0.05, 5.05), 0.0);
}

#[test]
fn the_radius_is_that_of_tool_d_with_its_wear() {
    // 0.5 mm of wear leaves 0.5 mm on the wall; the cut itself keeps the 6 mm tool.
    let comp = run_with("linuxcnc", "1 flat 6 wear=0.5", POCKET);
    let by_hand = run("G0 X0 Y0\nG1 Z-2 F200\nG1 X6.5 Y0 F500\nG3 I-6.5\nG1 X0 Y0\nG0 Z5\nM30\n");
    same_stock(&comp, &by_hand);
    assert_eq!(h(&comp.dexel, 9.45, 0.05), -2.0);
    assert_eq!(h(&comp.dexel, 9.55, 0.05), 0.0);
    // `comp=` is the diameter in the D register, here of another number than the tool.
    let other = POCKET.replace("D1", "D7");
    let comp = run_with("linuxcnc", "1 flat 6\n7 flat 6 comp=7", &other);
    same_stock(&comp, &by_hand);
    // LinuxCNC: without D, the tool in the spindle.
    let loaded = run(&POCKET.replace("D1 ", ""));
    same_stock(&loaded, &run(POCKET));
    // Haas: D0 is no offset, so the tool centre is on the programmed path.
    let dotted = "G0 X0. Y0.\nG1 Z-2. F200.\nG41 D0 G1 X10. Y0. F500.\nG3 I-10.\nG40 G1 X0. Y0.\nG0 Z5.\nM30\n";
    let zero = run_with("haas", common::TABLE, dotted);
    assert_eq!(refused(&zero), vec![]);
    assert_eq!(h(&zero.dexel, 12.95, 0.05), -2.0);
}

#[test]
fn an_inside_radius_smaller_than_the_tool_is_refused() {
    // A pocket of radius 2 for a tool of radius 3.
    let o =
        run("G0 X-2 Y0\nG1 Z-2 F200\nG41 D1 G1 X2 Y0 F500\nG3 I-2\nG40 G1 X-2 Y0\nG0 Z5\nM30\n");
    let found = refused(&o);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 8);
    assert!(
        found[0].1.contains("inside arc of radius 2.0000 mm"),
        "{found:?}"
    );
    assert!(found[0].1.contains("gouge"), "{found:?}");
    assert!(!o.report.pass && o.report.errors >= 1);
    // An inside corner between two lines: the second is 2 mm long, the tool radius 5 mm.
    let o = run(
        "G0 X0 Y0\nG1 Z-2 F200\nG41 D5 G1 X10 Y0 F500\nG1 Y10\nG1 X8\nG1 Y15\nG40 G1 X0 Y15\nG0 Z5\nM30\n",
    );
    let found = refused(&o);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 9);
    assert!(found[0].1.contains("inside corner"), "{found:?}");
    assert!(!o.report.pass);
}

#[test]
fn g41_engaged_on_an_arc_is_refused() {
    let o = run("G0 X10 Y0\nG1 Z-2 F200\nG41 D1 G3 I-10 F500\nG40 G1 X0 Y0\nG0 Z5\nM30\n");
    let found = refused(&o);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 7);
    assert!(found[0].1.contains("engaged on an arc"), "{found:?}");
    assert!(!o.report.pass);
    // The error says what was simulated: the path as programmed.
    assert!(found[0].1.ends_with("the path is simulated as programmed"));
    let programmed = run("G0 X10 Y0\nG1 Z-2 F200\nG3 I-10 F500\nG1 X0 Y0\nG0 Z5\nM30\n");
    assert_eq!(o.dexel.h, programmed.dexel.h);
}

#[test]
fn each_case_that_is_not_followed_is_one_error() {
    let start = "G0 X0 Y0\nG1 Z-1 F200\n";
    let on = "G41 D1 G1 X10 Y0\nG1 X10 Y10\n";
    let dotted = "G41 D1 G1 X10. Y0.\nG1 X10. Y10.\n";
    let cases: [(&str, String, &str); 19] = [
        (
            "linuxcnc",
            format!("G18\n{start}{on}G40 G1 X0 Y0\n"),
            "G17 only",
        ),
        (
            "linuxcnc",
            format!("{start}{on}G18\nG1 X0 Y10\n"),
            "G17 to G18 or G19",
        ),
        (
            "linuxcnc",
            format!("{start}G41 D9 G1 X10 Y0\n"),
            "D9 is not a tool",
        ),
        (
            "linuxcnc",
            format!("{start}G41 D0 G1 X10 Y0\n"),
            "D0 is not followed",
        ),
        (
            "linuxcnc",
            format!("{start}G41 D1.5 G1 X10 Y0\n"),
            "not a tool number",
        ),
        ("fanuc", format!("{start}G41 G1 X10. Y0.\n"), "no D word"),
        (
            "linuxcnc",
            format!("{start}{on}G42 D1 X0\n"),
            "while compensation is on",
        ),
        (
            "linuxcnc",
            format!("{start}{on}G40\nG3 X0 Y10 I-5 J0\n"),
            "after G40 is an arc",
        ),
        (
            "linuxcnc",
            format!("{start}{on}G40 G1 X8 Y10\n"),
            "shorter than the tool diameter",
        ),
        (
            "linuxcnc",
            format!("{start}{on}G1 Z-2\nG1 X0\n"),
            "no travel in X or Y",
        ),
        (
            "linuxcnc",
            format!("{start}{on}G81 X5 Y5 Z-3 R1\nG80\n"),
            "not G0, G1, G2 or G3",
        ),
        (
            "linuxcnc",
            format!("{start}G41 D1 G1 X1 Y0\nG1 Y10\n"),
            "shorter than the tool radius",
        ),
        (
            "fanuc",
            format!("{start}G41 D1 G1 X10. Y0. I1. J0.\n"),
            "I, J or K on a straight",
        ),
        (
            "fanuc",
            format!("{start}{dotted}D99\nG1 X0.\nG40 Y0.\n"),
            "another D word",
        ),
        (
            "fanuc",
            format!("{start}{dotted}G1 X0. D2\nG40 Y0.\n"),
            "another D word",
        ),
        (
            "fanuc",
            format!("{start}{dotted}G4 X1. D2\nG1 X0.\nG40 Y0.\n"),
            "another D word",
        ),
        (
            "fanuc",
            format!("{start}G41 D0 G1 X10. Y0.\nD1\nG1 Y10.\nG40 X0.\n"),
            "another D word",
        ),
        (
            "fanuc",
            format!("{start}{dotted}G18\nG17\nG1 X0.\nG40 Y0.\n"),
            "G17 to G18 or G19",
        ),
        (
            "linuxcnc",
            format!("{start}{on}G19\nG17\nG1 X0\nG40 Y0\n"),
            "G17 to G18 or G19",
        ),
    ];
    for (control, body, text) in cases {
        let o = run_with(control, common::TABLE, &format!("{body}G0 Z5\nM30\n"));
        let found = refused(&o);
        assert_eq!(found.len(), 1, "{body}: {found:?}");
        assert!(found[0].1.contains(text), "{body}: {found:?}");
        assert!(!o.report.pass, "{body}");
    }
    // A program that ends in the lead-in, and a tool change while compensation is on.
    let o = run(&format!("{start}G41 D1 G1 X10 Y0\nM30\n"));
    assert!(refused(&o)[0].1.contains("right after the lead-in"));
    let o = run(&format!("{start}{on}T5 M6\nG40\nM30\n"));
    assert!(refused(&o)[0].1.contains("a tool change"));
}

#[test]
fn a_held_move_keeps_the_spindle_state_of_its_own_block() {
    // The move to X0 cuts with the spindle stopped; M3 comes after it, and before the next move.
    let cut_off = |o: &Outcome| -> Vec<usize> {
        let found = o.report.issues.iter();
        let found = found.filter(|i| i.rule == "cut-spindle-off");
        found.map(|i| i.line).collect()
    };
    let late = "M5\nG0 X-40 Y0\nG1 Z-1 F200\nG41 D1 G1 X-30\nX0\nM3\nX10\nG40 X30\nG0 Z5\nM30\n";
    let o = run(late);
    assert_eq!(refused(&o), vec![]);
    assert_eq!(cut_off(&o), vec![9]);
    assert!(!o.report.pass);
    // The other way round: M5 after the last cut does not stop the spindle of that cut.
    let early = "G0 X-40 Y0\nG1 Z-1 F200\nG41 D1 G1 X-30\nX30\nM5\nG40 X40\nG0 Z5\nM30\n";
    let o = run(early);
    assert_eq!((refused(&o), cut_off(&o)), (vec![], vec![]));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    // A tool change is refused, and the held move is still cut by the tool that made it.
    let o = run("G0 X-40 Y0\nG1 Z-1 F200\nG41 D1 G1 X-30\nX0\nT5 M6\nG40\nM30\n");
    assert!(refused(&o)[0].1.contains("a tool change"));
    // Near its end the tool centre is on Y0.1: T1 reaches Y3.1, and T5 would reach Y5.1.
    assert_eq!(h(&o.dexel, -1.05, 2.05), -1.0);
    assert_eq!(h(&o.dexel, -1.05, 4.05), 0.0);
}

/// A D whose register value is zero still starts the offset (FANUC B-64694EN-2/01 p.129), so every
/// rule holds: engaging on an arc is the alarm PS0034 (B-64697EN/01 p.411). Only D0 is no offset.
#[test]
fn a_compensation_radius_of_zero_keeps_the_rules() {
    let zero = "1 flat 6 comp=0";
    let arc = "G0 X10 Y0\nG1 Z-2 F200\nG41 D1 G3 I-10 F500\nG40 G1 X0 Y0\nG0 Z5\nM30\n";
    let o = run_with("linuxcnc", zero, arc);
    let found = refused(&o);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("engaged on an arc"), "{found:?}");
    assert!(!o.report.pass);
    // The same on FANUC, where the alarm is named above (the program needs decimal points).
    let dotted = arc.replace("10 ", "10. ").replace("I-10", "I-10.");
    let o = run_with("fanuc", zero, &dotted.replace("Z-2 ", "Z-2. "));
    assert_eq!(refused(&o).len(), 1, "{:?}", o.report.issues);
    // Haas D0: the control starts no offset (p.252), so the arc is not refused.
    let d0 = dotted.replace("Z-2 ", "Z-2. ").replace("D1", "D0");
    assert_eq!(refused(&run_with("haas", common::TABLE, &d0)), vec![]);
    // A contour with a zero radius is the programmed path itself, corners and all.
    let comp = run_with("linuxcnc", zero, BOSS);
    same_stock(&comp, &run_with("linuxcnc", zero, &uncompensated(BOSS)));
}

#[test]
fn the_same_d_and_g17_again_change_nothing() {
    let again = POCKET.replace("G3 I-10", "G17 D1\nG3 I-10 D1");
    same_stock(&run(&again), &run(POCKET));
}
