//! Rotation (G68), mirror (G51.1, G101), polar coordinates (G16) and scaling (G51): each program is
//! compared, move by move, with the same path written out by hand, and each use that is not
//! simulated is an error. All programs are written by us.

mod common;

use common::{h, rules, run};
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{MoveKind, Options, Program, interpret};
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nM3\n";

fn read(control: &str, body: &str) -> Program {
    let o = Options {
        chord_mm: 0.01,
        ..Options::default()
    };
    interpret(
        &format!("{HEAD}{body}\nM30\n"),
        &Dialect::by_name(control).unwrap(),
        &o,
    )
}

fn of(p: &Program, s: Severity) -> Vec<&str> {
    let found = p.issues.iter().filter(|i| i.severity == s);
    found.map(|i| i.text.as_str()).collect()
}

type Path = Vec<(MoveKind, [Option<f64>; 3], [f64; 3])>;

fn path(p: &Program) -> Path {
    p.moves.iter().map(|m| (m.kind, m.from, m.to)).collect()
}

/// The program with a transform moves the tool as the one written out by hand, within `tol`.
fn same(control: &str, with: &str, by_hand: &str, tol: f64) {
    let (a, b) = (read(control, with), read(control, by_hand));
    assert!(of(&a, Severity::Error).is_empty(), "{with}: {:?}", a.issues);
    assert!(of(&b, Severity::Error).is_empty(), "{:?}", b.issues);
    let (a, b) = (path(&a), path(&b));
    assert_eq!(a.len(), b.len(), "{with}");
    assert!(!a.is_empty());
    for (m, n) in a.iter().zip(&b) {
        assert_eq!(m.0, n.0, "{with}");
        for i in 0..3 {
            assert!((m.2[i] - n.2[i]).abs() <= tol, "{with}: {m:?} {n:?}");
            match (m.1[i], n.1[i]) {
                (Some(x), Some(y)) => assert!((x - y).abs() <= tol, "{with}: {m:?} {n:?}"),
                (x, y) => assert_eq!(x, y, "{with}"),
            }
        }
    }
}

fn refused(control: &str, body: &str, part: &str) {
    let p = read(control, body);
    let errors = of(&p, Severity::Error);
    assert!(
        errors.iter().any(|t| t.contains(part)),
        "{control} {body}: {errors:?}"
    );
}

#[test]
fn a_rotated_rectangle() {
    for control in ["fanuc", "haas"] {
        // A quarter turn counterclockwise about X10 Y5: (x, y) goes to (15 - y, x - 5).
        same(
            control,
            "G68 X10. Y5. R90.\nG0 X20. Y0. Z5.\nG1 Z-1. F100\nX30.\nY10.\nX20.\nY0.\nG0 Z5.\nG69\nG0 X1. Y2.",
            "G0 X15. Y15. Z5.\nG1 Z-1. F100\nY25.\nX5.\nY15.\nX15.\nG0 Z5.\nG0 X1. Y2.",
            1e-9,
        );
        // 30 degrees about work zero: 20 cos 30 = 17.32051, 10 sin 30 = 5.
        same(
            control,
            "G68 X0. Y0. R30.\nG0 X20. Y0. Z5.\nG1 Y10. F100",
            "G0 X17.32051 Y10. Z5.\nG1 X12.32051 Y18.66025 F100",
            1e-4,
        );
    }
    // Incremental words are in the turned directions, once a move has set both axes.
    same(
        "fanuc",
        "G68 X0. Y0. R90.\nG0 X10. Y0. Z5.\nG91 G1 X5. F100\nY2.\nG90",
        "G0 X0. Y10. Z5.\nG1 Y15. F100\nX-2.",
        1e-9,
    );
    // An inch program: the centre is in inch, the angle is not scaled.
    same(
        "haas",
        "G20\nG68 X1. Y0. R90.\nG0 X2. Y0. Z1.\nG1 Y1. F10.",
        "G20\nG0 X1. Y1. Z1.\nG1 X0. F10.",
        1e-9,
    );
    // No centre: the position of the tool.
    same(
        "haas",
        "G0 X10. Y5. Z5.\nG68 R90.\nG0 X20. Y5.",
        "G0 X10. Y5. Z5.\nG0 X10. Y15.",
        1e-9,
    );
}

#[test]
fn an_arc_and_a_hole_pattern_under_rotation() {
    same(
        "fanuc",
        "G68 X0. Y0. R90.\nG0 X10. Y0. Z5.\nG3 X0. Y10. I-10. J0. F100\nG2 X10. Y20. R10.",
        "G0 X0. Y10. Z5.\nG3 X-10. Y0. I0. J-10. F100\nG2 X-20. Y10. R10.",
        1e-9,
    );
    same(
        "haas",
        "G68 X0. Y0. R90.\nG0 X10. Y0. Z5.\nG99 G81 X10. Y0. Z-3. R1. F100\nX20.\nY5.\nG80\nG69",
        "G0 X0. Y10. Z5.\nG99 G81 X0. Y10. Z-3. R1. F100\nY20.\nX-5.\nG80",
        1e-9,
    );
}

#[test]
fn a_mirror_turns_arcs_over_and_goes_axis_by_axis() {
    // Mirrored at X5: x goes to 10 - x, and G2 to G3.
    same(
        "fanuc",
        "G51.1 X5.\nG0 X10. Y0. Z5.\nG2 X20. Y10. I10. J0. F100\nG1 X30.\nG50.1 X0.\nG0 X1. Y2.",
        "G0 X0. Y0. Z5.\nG3 X-10. Y10. I-10. J0. F100\nG1 X-20.\nG0 X1. Y2.",
        1e-9,
    );
    // Both axes, one after the other, and one of them taken off again.
    same(
        "fanuc",
        "G51.1 X0.\nG51.1 Y0.\nG0 X10. Y5. Z5.\nG50.1 X0.\nG0 X10. Y5.\nG50.1 Y0.\nG0 X10. Y5.",
        "G0 X-10. Y-5. Z5.\nG0 X10. Y-5.\nG0 X10. Y5.",
        1e-9,
    );
    same(
        "haas",
        "G101 X0.\nG0 X10. Y5. Z5.\nG98 G81 X10. Y5. Z-3. R1. F100\nX20.\nG80\nG100 X0.\nG0 X10. Y5.",
        "G0 X-10. Y5. Z5.\nG98 G81 X-10. Y5. Z-3. R1. F100\nX-20.\nG80\nG0 X10. Y5.",
        1e-9,
    );
    // A cancel with nothing in force moves nothing, though G1 is in force.
    same(
        "fanuc",
        "G0 X10. Y5. Z5.\nG1 X11. F100\nG50.1 X0. Y0.\nY6.",
        "G0 X10. Y5. Z5.\nG1 X11. F100\nY6.",
        0.0,
    );
}

#[test]
fn polar_coordinates_make_a_bolt_circle() {
    same(
        "fanuc",
        "G0 Z5.\nG16\nG99 G81 X20. Y0. Z-3. R1. F100\nY90.\nY180.\nX10. Y-90.\nG80\nG15\nG0 X1. Y2.",
        "G0 Z5.\nG99 G81 X20. Y0. Z-3. R1. F100\nX0. Y20.\nX-20. Y0.\nX0. Y-10.\nG80\nG0 X1. Y2.",
        1e-9,
    );
    // The angle is not scaled in inch; an arc has R.
    same(
        "fanuc",
        "G20\nG16\nG0 X1. Y0. Z1.\nG3 Y90. R1. F10.",
        "G20\nG0 X1. Y0. Z1.\nG3 X0. Y1. R1. F10.",
        1e-9,
    );
}

#[test]
fn scaling_about_a_point() {
    // By 2 about X10 Y0 Z0: x goes to 2x - 10.
    same(
        "haas",
        "G51 X10. Y0. Z0. P2.\nG0 X15. Y0. Z5.\nG1 Z-1. F100\nX20.\nY5.\nG50\nG0 X1. Y2. Z20.",
        "G0 X20. Y0. Z10.\nG1 Z-2. F100\nX30.\nY10.\nG0 X1. Y2. Z20.",
        1e-9,
    );
    // The levels of a cycle too (Haas p.392).
    same(
        "haas",
        "G51 X0. Y0. Z0. P0.5\nG0 X10. Y0. Z8.\nG98 G81 X10. Y0. Z-6. R2. F100\nY10.\nG80\nG50",
        "G0 X5. Y0. Z4.\nG98 G81 X5. Y0. Z-3. R1. F100\nY5.\nG80",
        1e-9,
    );
    // Centroid: a factor for each axis, and a negative one is a mirror.
    same(
        "centroid",
        "G51 X0 Y0 I-1 J1\nG0 X10 Y0 Z5\nG2 X20 Y10 I10 J0 F100\nG50",
        "G0 X-10 Y0 Z5\nG3 X-20 Y10 I-10 J0 F100",
        1e-9,
    );
    same(
        "centroid",
        "G51 X0 Y0 I2 J3\nG0 X10 Y1 Z5\nG1 Y2 F100",
        "G0 X20 Y3 Z5\nG1 Y6 F100",
        1e-9,
    );
    // An arc made larger keeps the chord tolerance.
    let small = read("haas", "G0 X10. Y0. Z5.\nG2 I-10. J0. F100")
        .moves
        .len();
    let large = read(
        "haas",
        "G51 X0. Y0. Z0. P100.\nG0 X10. Y0. Z5.\nG2 I-10. J0. F100",
    );
    assert!(large.moves.len() > 8 * small);
    for m in &large.moves[1..] {
        let (f, t) = (m.from.map(Option::unwrap), m.to);
        let mid = ((f[0] + t[0]) / 2.0).hypot((f[1] + t[1]) / 2.0);
        assert!(1000.0 - mid <= 0.0101, "{mid}");
    }
    // FANUC: which axes are scaled is a parameter, and the report says so.
    let p = read("fanuc", "G51 X0. Y0. Z0. P0.5\nG0 X10. Y4. Z6.");
    assert!(of(&p, Severity::Error).is_empty(), "{:?}", p.issues);
    assert!(of(&p, Severity::Warning)[0].contains("5401"));
    assert_eq!(p.moves[0].to, [5.0, 2.0, 3.0]);
}

#[test]
fn the_cut_is_where_the_transform_puts_it() {
    let pocket = "G0 X10. Y5. Z5.\nG1 Z-2. F100\nX15.\nG0 Z5.\n";
    let p = format!("{HEAD}G51.1 X0.\n{pocket}G50.1 X0.\nM30\n");
    let o = run("fanuc", &p, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert_eq!(h(&o.dexel, -12.05, 5.05), -2.0);
    assert_eq!(h(&o.dexel, 12.05, 5.05), 0.0);
    // A rapid at X30, beside the stock, is over it after the turn: from X-40 to X20 at Y0.
    let rapid = "G0 X30. Y70. Z5.\nZ-1.\nX30. Y10.\nM30\n";
    let o = run("fanuc", &format!("{HEAD}{rapid}"), None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    let o = run("fanuc", &format!("{HEAD}G68 X30. Y0. R90.\n{rapid}"), None);
    assert!(rules(&o).contains(&("rapid-into-stock", 7)));
    // The report says what was applied.
    assert!(rules(&o).contains(&("transform", 4)));
}

#[test]
fn an_axis_that_the_first_move_leaves_out() {
    // Turned: both axes move, so both are needed.
    refused(
        "fanuc",
        "G0 X1. Y1. Z5.\nG68 X0. Y0. R30.\nG0 X5.",
        "both X and Y",
    );
    for end in ["G69", "G50.1 X0."] {
        let start = if end == "G69" {
            "G68 X0. Y0. R30."
        } else {
            "G51.1 X0."
        };
        let body = format!("G0 X1. Y1. Z5.\n{start}\nG0 X5. Y5.\n{end}\nG91 G0 X1.");
        refused("fanuc", &body, "incremental X in the first move");
        let body = format!("G0 X1. Y1. Z5.\n{start}\nG0 X5. Y5.\n{end}\nG2 X9. Y5. R2. F100");
        refused("fanuc", &body, "an arc as the first move");
    }
    // Mirrored: the axis stays, with a warning, once.
    let p = read("fanuc", "G0 X3. Y1. Z5.\nG51.1 X0.\nG0 Y5.\nG0 Y6.\nG0 X4.");
    assert!(of(&p, Severity::Error).is_empty());
    let warned = of(&p, Severity::Warning);
    assert!(warned.len() == 1 && warned[0].starts_with("X is not in"));
    assert_eq!(p.moves[1].to, [3.0, 5.0, 5.0]);
    assert_eq!(p.moves[3].to, [-4.0, 6.0, 5.0]);
}

#[test]
fn what_is_not_simulated_is_an_error() {
    let go = "G0 X1. Y1. Z5.\n";
    for (control, body, part) in [
        // One at a time.
        ("fanuc", "G68 X0. Y0. R30.\nG51.1 X0.", "one at a time"),
        (
            "fanuc",
            "G51 X0. Y0. Z0. P2.\nG68 X0. Y0. R30.",
            "one at a time",
        ),
        ("fanuc", "G68 X0. Y0. R30.\nG16", "one at a time"),
        (
            "fanuc",
            "G68 X0. Y0. R30.\nG68 X0. Y0. R40.",
            "one at a time",
        ),
        ("haas", "G101 X0.\nG51 X0. Y0. Z0. P2.", "one at a time"),
        // Settings and meanings that no fact gives.
        ("fanuc", "G68 X0. Y0.", "no R"),
        ("fanuc", "G68 X0. Y0. R30", "no decimal point"),
        ("fanuc", "G68 X0. Y0. Z0. I0. J1. K0. R30.", "in space"),
        ("fanuc", "G91\nG68 X0. Y0. R30.", "in G91"),
        ("fanuc", "G18\nG68 X0. Z0. R30.", "outside the XY plane"),
        ("haas", "G68 X0. Y0. R400.", "over 360"),
        ("haas", "G51 X0. Y0. Z0.", "no P"),
        ("haas", "G51 X0. Y0. Z0. P2", "no decimal point in P"),
        ("haas", "G51 X0. Y0. Z0. P0.", "outside 0.001"),
        ("haas", "G51 X0. Y0. Z0. P-1.", "outside 0.001"),
        ("fanuc", "G51 X0. Y0. P2.", "all of X, Y and Z"),
        ("fanuc", "G51 X0. Y0. Z0. I1. J2. K1.", "I, J or K"),
        ("haas", "G101 X5.", "not zero"),
        ("haas", "G101 Z0.", "with Z"),
        ("haas", "G0 G101 X0.", "another G code"),
        ("fanuc", "G51.1 X0.\nG51.1 X5.", "mirrored already"),
        ("fanuc", "G51.1 X0.\nG50.1", "no X or Y to cancel"),
        // Not allowed, or not known, under a transform.
        ("fanuc", "G68 X0. Y0. R30.\nG17", "G17 under"),
        ("haas", "G68 X0. Y0. R30.\nG18", "G18 under"),
        ("fanuc", "G68 X0. Y0. R30.\nG55", "G55 under"),
        ("haas", "G68 X0. Y0. R30.\nG28 Z6.", "G28 under"),
        ("fanuc", "G51.1 X0.\nG53 Z0.", "G53 under"),
        ("fanuc", "G16\nG28 X5. Y0.", "G28 under"),
        ("fanuc", "G16\nG0 X5.", "needs a radius"),
        ("fanuc", "G16\nG91 G0 X5. Y0.", "in G91"),
        ("fanuc", "G16\nG0 X5. Y0.\nG3 Y90. I-5. F100", "needs R"),
        (
            "fanuc",
            "G16\nG0 X5. Y0.\nG3 Y90. R5. I-8. J0. F100",
            "no I, J",
        ),
        // A cycle that drills no hole is not the first move.
        (
            "fanuc",
            "G68 X0. Y0. R90.\nG81 X2. Y3. R1. Z-2. K0 F100\nX4.",
            "both X and Y",
        ),
        (
            "haas",
            "G68 X0. Y0. R90.\nG81 X2. Y3. R1. Z-2. L0 F100\nX4.",
            "both X and Y",
        ),
        (
            "fanuc",
            "G16\nG81 X2. Y3. R1. Z-2. K0 F100\nY90.",
            "needs a radius",
        ),
        // Another code that takes the words of the block, or moves the tool.
        ("fanuc", "G53 G68 X0. Y0. R90.", "with G53"),
        ("haas", "G68 X0. Y0. R90. G53", "with G53"),
        ("haas", "G28 G51 X0. Y0. Z0. P2.", "with G28"),
        ("fanuc", "G30 G51.1 X0.", "with G30"),
        ("fanuc", "G53 G16", "with G53"),
        ("centroid", "G4 G51 X0 Y0 I2 J2", "with G4"),
        ("fanuc", "G51.1 X0.\nG50.1 X0. G4 P100", "with G4"),
        ("fanuc", "G53 G50.1 X0.", "with G53"),
        // FANUC: no polar coordinates in AI contour control, in either order.
        ("fanuc", "G05.1 Q1\nG16", "AI contour"),
        ("fanuc", "G05.1 Q1 G16", "AI contour"),
        ("fanuc", "G08 P1\nG16", "AI contour"),
        ("fanuc", "G16\nG05.1 Q1", "AI contour"),
        ("fanuc", "G16\nG08 P1", "AI contour"),
        // A centre so far away that the path loses its digits.
        (
            "fanuc",
            "G68 X1000000000000000000. Y0. R0.",
            "of its centre",
        ),
        ("haas", "G51 X0. Y-1000001. Z0. P2.", "of its centre"),
        ("fanuc", "G51.1 X1000001.", "of its centre"),
        (
            "centroid",
            "G51 X0 Y0 I2 J3\nG0 X1 Y1\nG2 X3 Y1 R1 F100",
            "uneven",
        ),
        ("centroid", "G51 X0 Y0 K-1", "outside 0.001"),
        (
            "centroid",
            "G51 X0 Y0 Z0 K2\nG0 X1 Y1 Z5\nG81 X1 Y1 Z-1 R1 F100",
            "Z scaled",
        ),
        (
            "haas",
            "G51 X0. Y0. Z0. P2.\nG81 X1. Y1. Z-1. R1. F100",
            "give Z in a move",
        ),
        (
            "haas",
            "G81 X1. Y1. Z-1. R1. F100\nG51 X0. Y0. Z0. P2.",
            "canned cycle",
        ),
        // Cutter compensation with a transform, in either order.
        ("fanuc", "G68 X0. Y0. R30.\nG41 D1 G1 X5. Y5. F100", "G41"),
        ("fanuc", "G41 D1 G1 X5. Y5. F100\nG51.1 X0.", "G41"),
        // Controls whose facts do not give the code.
        ("centroid", "G68 X0 Y0 R30", "G68"),
        ("linuxcnc", "G68 X0 Y0 R30", "G68"),
        ("tormach", "G51 X0 Y0 P2", "G51"),
        ("haas", "G16", "G16"),
        ("haas", "G51.1 X0.", "G51.1"),
        ("fanuc", "G101 X0.", "G101"),
    ] {
        refused(control, &format!("{go}{body}"), part);
    }
    // AI contour control that is off again, or that is on under a rotation, is allowed.
    for body in [
        "G05.1 Q1\nG05.1 Q0\nG16\nG05.1 Q0\nG0 X5. Y0. Z5.",
        "G08 P1\nG08 P0\nG16\nG0 X5. Y0. Z5.",
        "G05.1 Q1\nG68 X0. Y0. R30.\nG0 X5. Y0. Z5.",
    ] {
        let p = read("fanuc", body);
        assert!(of(&p, Severity::Error).is_empty(), "{body}: {:?}", p.issues);
    }
    // The safe-start line of many programs stays clean.
    for control in ["linuxcnc", "tormach", "fanuc", "centroid", "haas"] {
        let p = read(control, "G17 G40 G80 G49 G50 G69\nG0 X1. Y1. Z5.");
        assert!(p.issues.iter().all(|i| i.severity == Severity::Note));
    }
}
