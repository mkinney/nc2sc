//! The SINUMERIK dialect (#5): what its programs cut, and that each word outside the subset is an
//! error. The programs are written by hand for these tests, from the facts in data/ncfacts.

mod common;

use common::{block, h, run};
use gcode_sim::Outcome;
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, Program, interpret};
use gcode_sim::issue::{Severity, Units};

const HEAD: &str = "G17 G90 G710\nT1 M6 D1\nS5000 M3\n";

/// The program after the usual head (three lines), interpreted.
fn read(body: &str) -> Program {
    let d = Dialect::by_name("sinumerik").unwrap();
    let o = Options {
        chord_mm: 0.002,
        ..Options::default()
    };
    interpret(&format!("{HEAD}{body}"), &d, &o)
}

fn errors(p: &Program) -> Vec<(&'static str, usize)> {
    let bad = p.issues.iter().filter(|i| i.severity == Severity::Error);
    bad.map(|i| (i.rule, i.line)).collect()
}

/// The end of the last move, with no error in the run.
fn end(body: &str) -> [f64; 3] {
    let p = read(body);
    assert_eq!(errors(&p), [], "{body}");
    p.moves.last().unwrap().to
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// The largest distance of the feed moves' ends from a point in XY, and the smallest.
fn radii(p: &Program, x: f64, y: f64, line: usize) -> (f64, f64) {
    let ends = p.moves.iter().filter(|m| m.line == line);
    ends.map(|m| (m.to[0] - x).hypot(m.to[1] - y))
        .fold((0.0, f64::MAX), |(hi, lo), r| (hi.max(r), lo.min(r)))
}

fn sweep(p: &Program, x: f64, y: f64, line: usize) -> f64 {
    let mut total = 0.0;
    for m in p.moves.iter().filter(|m| m.line == line) {
        let from = [m.from[0].unwrap() - x, m.from[1].unwrap() - y];
        let to = [m.to[0] - x, m.to[1] - y];
        let cross = from[0] * to[1] - from[1] * to[0];
        total += cross.atan2(from[0] * to[0] + from[1] * to[1]);
    }
    total.to_degrees()
}

fn no_errors(o: &Outcome) {
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
}

#[test]
fn a_program_with_cr_arcs_cuts_the_same_part_as_the_iso_one() {
    let mpf = "%_N_SLOT_MPF\n; a slot with round corners\nN10 G17 G90 G710 G54\nN20 T1 M6\nN30 D1 S5000 M3 M8\nMSG(\"slot (rough); T1\")\n\
        N40 G0 X-10 Y-10\nN50 Z=5\nN60 G1 Z-3 F200\nN70 X5\nN80 G3 X=10 Y=-5 CR=5\nN90 G1 Y=AC(5)\n\
        N100 G3 X5 Y=IC(5) I-5 J0\nN110 G1 X=IC(-15)\nN120 G0 Z5 ; up\nN130 G0 SUPA Z0 D0\nN140 M30\n";
    let iso = "G17 G90 G21 G54\nT1 M6\nS5000 M3\nG0 X-10 Y-10\nZ5\nG1 Z-3 F200\nX5\nG3 X10 Y-5 R5\nG1 Y5\n\
        G3 X5 Y10 I-5 J0\nG1 X-10\nG0 Z5\nG53 G0 Z0\nM30\n";
    let (a, b) = (run("sinumerik", mpf, None), run("linuxcnc", iso, None));
    no_errors(&a);
    no_errors(&b);
    assert_eq!(a.dexel.h, b.dexel.h);
    assert!((h(&a.dexel, 0.0, -10.0) + 3.0).abs() < 1e-6);
    assert!((h(&a.dexel, 10.0, 0.0) + 3.0).abs() < 1e-6);
    assert!(h(&a.dexel, 0.0, 0.0).abs() < 1e-6);
    // The corner of the slot is round: its sharp outer corner stays.
    assert!(h(&a.dexel, 12.5, -12.5).abs() < 1e-6);
}

#[test]
fn the_part_is_compared_with_a_model() {
    let mut s = String::from("G17 G90 G71\nT5 M6\nS5000 M3\nG0 Z5\nG0 X-26 Y-23\nG1 Z-1 F500\n");
    for i in 0..8 {
        let x = if i % 2 == 0 { 26 } else { -26 };
        s.push_str(&format!("G1 X{x}\nG1 Y=IC(6)\n"));
    }
    s.push_str("G0 Z5\nM30\n");
    let part = |top| block([-20.0, -20.0, -10.0], [20.0, 20.0, top]);
    let good = run("sinumerik", &s, Some(&part(-1.0)));
    no_errors(&good);
    assert!(good.report.pass, "{:?}", good.report.issues);
    assert!(!run("sinumerik", &s, Some(&part(-0.5))).report.pass);
}

#[test]
fn units_of_all_four_codes() {
    for (code, unit, mm) in [
        ("G70", Units::Inch, 25.4),
        ("G700", Units::Inch, 25.4),
        ("G71", Units::Mm, 1.0),
        ("G710", Units::Mm, 1.0),
    ] {
        // The unit holds for the whole block, also when its code is after the axis word.
        let p = read(&format!("G0 X1 Y=IC(0) {code}\n").replace("Y=IC(0)", "Y2"));
        assert_eq!((p.units, errors(&p)), (Some(unit), vec![]), "{code}");
        assert!(near(
            end(&format!("G0 X1 Y2 Z3 {code}\n")),
            [mm, 2.0 * mm, 3.0 * mm]
        ));
    }
    let d = Dialect::by_name("sinumerik").unwrap();
    let p = interpret("G0 X1 Y1 Z1\n", &d, &Options::default());
    let i = p.issues.iter().find(|i| i.rule == "units-unset").unwrap();
    assert_eq!(i.severity, Severity::Error);
    assert!(i.text.contains("G70/G71/G700/G710"), "{}", i.text);
}

#[test]
fn ac_and_ic_hold_for_their_own_word_only() {
    let start = "G0 X10 Y10 Z10\n";
    for (block, to) in [
        ("G1 X=IC(2) Y5", [12.0, 5.0, 10.0]),
        ("G91 G1 X2 Y=AC(5)", [12.0, 5.0, 10.0]),
        ("G91 G1 X2 Y=AC(5)\nX1 Y1", [13.0, 6.0, 10.0]),
        ("G1 X=IC(-2)\nX1", [1.0, 10.0, 10.0]),
        ("G91 G1 X2\nG90 X2", [2.0, 10.0, 10.0]),
        ("g1 x=ic( 2 ) z = -1", [12.0, 10.0, -1.0]),
    ] {
        assert!(near(end(&format!("{start}{block}\n")), to), "{block}");
    }
}

#[test]
fn arcs_take_the_side_and_the_size_that_the_words_give() {
    let start = "G0 X10 Y0 Z1\n";
    // Line 5 is the arc; centre, radius and signed angle.
    for (arc, c, r, angle) in [
        ("G3 X0 Y10 CR=10", [0.0, 0.0], 10.0, 90.0),
        ("G2 X0 Y10 CR=10", [10.0, 10.0], 10.0, -90.0),
        ("G3 X0 Y10 CR=-10", [10.0, 10.0], 10.0, 270.0),
        ("G2 X0 Y10 CR=-10", [0.0, 0.0], 10.0, -270.0),
        ("G3 X0 Y10 I-10", [0.0, 0.0], 10.0, 90.0),
        ("G3 X0 Y10 I=AC(0) J=AC(0)", [0.0, 0.0], 10.0, 90.0),
        ("G3 X0 Y10 I=IC(-10) J0", [0.0, 0.0], 10.0, 90.0),
        ("G91 G3 X-10 Y10 I-10 J0", [0.0, 0.0], 10.0, 90.0),
        ("G91 G3 X-10 Y10 CR=10", [0.0, 0.0], 10.0, 90.0),
        ("G3 X10 Y0 I-10 J0", [0.0, 0.0], 10.0, 360.0),
        ("G2 I-10", [0.0, 0.0], 10.0, -360.0),
        ("G3 X0 Y10 Z-2 I-10 J0 TURN=2", [0.0, 0.0], 10.0, 810.0),
        ("G3 X0 Y10 I-10 J0 TURN=0", [0.0, 0.0], 10.0, 90.0),
    ] {
        let p = read(&format!("{start}{arc}\n"));
        assert_eq!(errors(&p), [], "{arc}");
        let (hi, lo) = radii(&p, c[0], c[1], 5);
        assert!((hi - r).abs() < 1e-6 && (lo - r).abs() < 1e-6, "{arc}");
        assert!((sweep(&p, c[0], c[1], 5) - angle).abs() < 1e-6, "{arc}");
    }
    // The depth of a helix is spread over all its turns.
    let p = read(&format!("{start}G3 X0 Y10 Z-2 I-10 J0 TURN=2\n"));
    let first = p.moves.iter().find(|m| m.line == 5 && m.to[2] < 0.0);
    let turns = p.moves.iter().filter(|m| m.line == 5).count();
    let at = p.moves.iter().position(|m| Some(m) == first).unwrap() - 1;
    assert!((at as f64 / turns as f64 - 1.0 / 3.0).abs() < 0.01);
}

#[test]
fn arcs_that_no_fact_covers_or_that_cannot_be_are_errors() {
    for arc in [
        "G3 X0 Y10",
        "G3 X0 Y10 CR=2",
        "G3 X10 Y0 CR=5",
        "G3 X0 Y10 CR=10 I-10",
        "G3 X0 Y10 CR=10 TURN=1",
        "G3 X0 Y10 K5",
        "G3 I-10 TURN=1",
        "G3 X0 Y10 I-10 TURN=1.5",
        "G3 X0 Y10 I-10 TURN=1000",
        "G1 X0 Y10 I-10",
        "G1 X0 Y10 CR=10",
        "G3 I0 J0",
        "G3 X10.001 CR=0",
    ] {
        let p = read(&format!("G0 X10 Y0 Z1\n{arc}\nG1 X=IC(1)\n"));
        // The position is not known after it, so an incremental move is an error too.
        assert_eq!(errors(&p), [("arc", 5), ("position", 6)], "{arc}");
        assert_eq!(p.moves.len(), 1, "{arc}");
    }
    // The two radii differ by 1 mm.
    let p = read("G0 X10 Y0 Z1\nG3 X0 Y11 I-10 J0\n");
    assert_eq!(errors(&p), [("arc-radius", 5)]);
    assert_eq!(errors(&read("G2 X0 Y10 CR=10\n")), [("arc", 4)]);
}

/// Each block is an error with this rule, moves nothing, and the position is not known after it.
#[test]
fn every_word_outside_the_subset_is_an_error() {
    for (rule, blocks) in [
        (
            "macro",
            &[
                "TRANS X10",
                "ATRANS Z-5",
                "ROT RPL=45",
                "MIRROR X0",
                "SCALE X2",
                "CYCLE83(5,0,1,-9,,3)",
                "MCALL CYCLE81(5,0,1,-9)",
                "POCKET3(5,0,1,-9)",
                "R1=5",
                "G1 X=R1",
                "G1 X=5+3",
                "G1 X5 Y=SIN(30)",
                "DEF REAL DEPTH",
                "IF R1>5 GOTOF END",
                "END:",
                "SUB1",
                "SUB1 P3",
                "$P_UIFR[1]=0",
                "T=\"DRILL\"",
                "TRAORI",
                "CIP X5 Y5 I1=2 J1=3",
                "G1 X5 RND=2",
                "G1 X5 CHF=2",
                "G1 ANG=30 X5",
                "G1 X5 (Z-3)",
                "(a comment)",
                "G1 X=DC(5)",
                "G0 X5 Y1EX2",
                "STOPRE",
                "OFFN=2",
                "%_N_NEXT_MPF",
                "EXTCALL \"BIG\"",
                "G3 X5 AR=30 I5",
                "G1 X20 MSG(R1+R2)",
            ][..],
        ),
        (
            "code-not-interpreted",
            &[
                "G5 X5",
                "G20",
                "G21",
                "G28 Z0",
                "G33 Z-5 K1",
                "G43 H1",
                "G63 Z-5",
                "G74 Z0",
                "G75 Z0",
                "G81 Z-5 R1",
                "G92 X0",
                "G110 X5",
                "G147 X5",
                "G291",
                "G331 Z-5 K1",
                "G332 Z5 K1",
                "G451",
                "G641 X5",
                "H1",
                "P2",
                "Q1",
                "R1",
                "E1",
                "O10",
            ],
        ),
        (
            "not-simulated",
            &["G58", "G59 X5", "G4 X5", "G0 G53 G91 Z0", "G0 SUPA Z=IC(5)"],
        ),
        (
            "axis-not-simulated",
            &["G1 A5", "G1 X5 B5", "C1", "U1", "V1", "W1"],
        ),
        ("subprogram", &["L10", "L10 P2"]),
        (
            "word-format",
            &[
                "G1 X5 X6",
                "G0 G1 X5",
                "G90 G91 X5",
                "G70 G71 X5",
                "G17 G18",
                "G54 G55",
                "G1.5",
                "T-1",
                "T1.5",
                "D1.5",
                "M3.5",
                "G1 X5 F=AC(5)",
                "G2 X5 CR=IC(5)",
                "T1 T2",
            ],
        ),
    ] {
        for b in blocks {
            let p = read(&format!("G0 X1 Y1 Z1\n{b}\nG90 G1 X=IC(1) F100\n"));
            let found = errors(&p);
            assert_eq!(found[0], (rule, 5), "{b}: {found:?}");
            assert!(found.contains(&("position", 6)), "{b}: {found:?}");
            assert_eq!(p.moves.len(), 1, "{b}");
        }
    }
    for m in ["M98", "M99", "M10", "M70", "M60", "M97"] {
        assert_eq!(
            errors(&read(&format!("{m}\n"))),
            [("code-not-interpreted", 4)]
        );
    }
}

#[test]
fn a_refused_block_ends_the_motion_mode() {
    let p = read("G1 X1 Y1 Z1 F100\nCYCLE800()\nX5 Y5 Z5\n");
    assert_eq!(errors(&p), [("macro", 5), ("no-motion-mode", 6)]);
    assert_eq!(errors(&read("X5\n")), [("no-motion-mode", 4)]);
}

#[test]
fn the_plane_at_power_on_is_g18() {
    let d = Dialect::by_name("sinumerik").unwrap();
    let of = |plane: &str| {
        let p =
            format!("G710 G90 {plane}\nT1 M6 D1\nS5000 M3\nG0 X10 Y0 Z5\nG3 X0 Y10 I-10 J0\nM30\n");
        errors(&interpret(
            &p,
            &d,
            &Options {
                chord_mm: 0.002,
                ..Options::default()
            },
        ))
    };
    assert_eq!(of("G17"), []);
    // The tool length is along another axis, and J is no centre word of the plane.
    assert_eq!(of(""), [("tool-place", 4), ("arc", 5)]);
}

#[test]
fn an_arc_with_too_many_chords_is_refused_and_not_made_coarser() {
    let start = "G0 X100 Y0 Z5\n";
    let p = read(&format!("{start}G3 X0 Y100 I-100 TURN=999\n"));
    assert_eq!((errors(&p), p.moves.len()), (vec![("arc", 5)], 1));
    let p = read(&format!("{start}G3 X0 Y100 I-100 TURN=9\n"));
    assert_eq!(errors(&p), []);
}

#[test]
fn a_move_with_the_tool_tip_elsewhere_is_an_error_once() {
    for (before, count) in [
        ("D0", 1),
        ("G500", 1),
        ("G18", 1),
        ("G19", 1),
        ("D0\nT2 M6", 1),
        ("G500\nG505", 0),
        ("D0\nD1", 0),
        ("G18\nG17", 0),
    ] {
        let p = read(&format!("{before}\nG0 X5 Y5 Z5\nX6\n"));
        let found = errors(&p);
        assert_eq!(found.len(), count, "{before}: {found:?}");
        assert!(found.iter().all(|e| e.0 == "tool-place"), "{before}");
        assert_eq!(p.moves.len(), 2, "{before}");
    }
    assert_eq!(errors(&read("D2\n")), [("not-simulated", 4)]);
    assert_eq!(
        errors(&read("G41 G1 X5 Y5 Z5 F100\n")),
        [("cutter-comp", 4)]
    );
    // To a machine position with no tool length is how these programs go to the tool change.
    for word in ["SUPA", "G53", "G153"] {
        let p = read(&format!("G0 X1 Y1 Z1\nG0 {word} Z0 D0\n"));
        assert_eq!((errors(&p), p.moves.len()), (vec![], 1), "{word}");
    }
}

#[test]
fn tool_changes() {
    let p = read("T2\nG0 X1 Y1 Z5\nM6\nG0 X2 Z5\nT=\"DRILL\" M6\nG0 X1 Y1 Z5\n");
    let used: Vec<_> = p.moves.iter().map(|m| m.tool).collect();
    assert_eq!(used, [Some(1), Some(2), None]);
    // The next M6 does not load the tool that was selected before the name.
    let p = read("T2\nT=\"DRILL\"\nM6\nG0 X1 Y1 Z5\n");
    assert_eq!(p.moves[0].tool, None);
    let p = read("G0 X1 Y1 Z1\nT2 M6 X5\n");
    assert_eq!((errors(&p), p.moves.len()), (vec![("tool-change", 5)], 1));
}

#[test]
fn the_program_ends_at_m2_m17_and_m30() {
    for end in ["M2", "M17", "M30", "M02"] {
        let p = read(&format!("G0 X1 Y1 Z1 {end}\nTRANS X5\n"));
        assert_eq!(
            (errors(&p), p.moves.len()),
            (vec![("after-end", 5)], 1),
            "{end}"
        );
    }
}
