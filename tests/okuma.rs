//! The Okuma OSP control (#8): G15 work offsets, the G56 tool length offset, arcs and the refusals.
//! Provenance: our own hand-written programs; the rules are from ncfacts `okuma-osp-p300` and
//! `okuma-osp-p200m` (pages in `src/okuma.rs`).

mod common;

use common::{block, config, h, rules, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

/// The start of a program: T1 (6 mm flat) over X0 Y0 at Z5, spindle on.
const HEAD: &str = "O1000\nG21 G90 G17 G40 G80\nT1 M6\nG15 H1\nS5000 M3\nG0 X0. Y0.\nG56 Z5. H1\n";
/// The lines of HEAD.
const HEAD_LINES: usize = 7;

fn after_head(body: &str) -> Outcome {
    run("okuma", &format!("{HEAD}{body}M2\n"), None)
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let bad = |i: &&gcode_sim::issue::Issue| i.severity == Severity::Error;
    let list = o.report.issues.iter().filter(bad);
    list.map(|i| (i.rule, i.line)).collect()
}

/// `body` gives exactly one error, `rule`, on its first line.
fn refused(body: &str, rule: &str) {
    let o = after_head(body);
    assert_eq!(
        errors(&o),
        [(rule, HEAD_LINES + 1)],
        "{body}: {:?}",
        o.report.issues
    );
    assert!(!o.report.pass, "{body}");
}

#[test]
fn a_program_with_g15_g56_and_arcs_cuts_the_part() {
    // T5 (10 mm flat) faces the 40 x 40 stock to Z-1 in work offset 2.
    let mut p = String::from(
        "OFACE (our own test)\nN1 G21 G90 G17\nN2 T5 M6\nN3 G15 H2\nN4 G0 X-26. Y-23. S5000 M3\nN5 G56 H5 Z5. M8\nG1 Z-1. F500\n",
    );
    for (i, y) in (-23..=23).step_by(6).enumerate() {
        let x = if i % 2 == 0 { 26 } else { -26 };
        p.push_str(&format!("G1 Y{y}.\nX{x}.\n"));
    }
    p.push_str("G0 Z5. M9\nG53\nG30 P1\nM5\nM2\n");
    let model = block([-20.0, -20.0, -10.0], [20.0, 20.0, -1.0]);
    let o = run("osp", &p, Some(&model));
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(o.report.warnings, 0, "{:?}", o.report.issues);
    assert!(o.report.pass);
    assert_eq!(o.report.control, "okuma");
    assert_eq!(o.report.work_offsets, ["G15 H2"]);
}

#[test]
fn arc_centres_are_incremental_in_g90_and_g91() {
    for end in ["X10. Y0.", "G91 X-20. Y0."] {
        // Half a circle of radius 10 about X0 Y0, counterclockwise through Y-10 or Y10.
        let (start, i) = if end.starts_with('X') {
            ("X-10.", "I10.")
        } else {
            ("X10.", "I-10.")
        };
        let o = after_head(&format!(
            "G0 {start}\nG1 Z-2. F100\nG3 {end} {i} J0.\nG90 G0 Z5.\n"
        ));
        assert_eq!(errors(&o), [], "{end}: {:?}", o.report.issues);
        let side = if end.starts_with('X') { -10.0 } else { 10.0 };
        assert!((h(&o.dexel, 0.05, side) + 2.0).abs() < 1e-6, "{end}");
        assert_eq!(h(&o.dexel, 0.05, -side), 0.0, "{end}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{end}");
    }
}

#[test]
fn full_circles_r_arcs_and_a_helix_are_cut() {
    // With no end point, I and J give a full circle.
    let o = after_head("G0 X10.\nG1 Z-2. F100\nG2 I-10.\nG0 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    for (x, y) in [(10.0, 0.0), (-10.0, 0.0), (0.0, 10.0), (0.0, -10.0)] {
        assert!((h(&o.dexel, x, y) + 2.0).abs() < 1e-6, "{x} {y}");
    }
    // A negative R is the arc of more than half a turn, here three quarters through X-10.
    let o = after_head("G0 X10.\nG1 Z-2. F100\nG3 X0. Y-10. R-10.\nG0 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert!(h(&o.dexel, -10.0, 0.05) < -1.9);
    // A positive R is the short one.
    let o = after_head("G0 X10.\nG1 Z-2. F100\nG2 X0. Y-10. R10.\nG0 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(h(&o.dexel, -10.0, 0.05), 0.0);
    assert!(h(&o.dexel, 7.07, -7.07) < -1.9);
    // Half a turn down to Z-2.
    let o = after_head("G0 X10.\nG1 Z0. F100\nG3 X-10. Y0. Z-2. I-10. J0.\nG0 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    let top = h(&o.dexel, 0.05, 12.5);
    assert!((-1.5..=-0.9).contains(&top), "{top}");
}

#[test]
fn an_arc_whose_end_radius_is_off_is_reported() {
    // The control refuses a difference of 0.020 mm or more; 0.019 mm passes.
    for (x, bad) in [
        ("10.019", false),
        ("10.02", true),
        ("9.98", true),
        ("10.5", true),
    ] {
        let o = after_head(&format!(
            "G0 X-10.\nG1 Z-1. F100\nG2 X{x} Y0. I10. J0.\nG0 Z5.\n"
        ));
        let want: &[(&str, usize)] = if bad {
            &[("arc-radius", HEAD_LINES + 3)]
        } else {
            &[]
        };
        assert_eq!(errors(&o), want, "{x}");
    }
    // An inch program has the same limit in mm: 0.0008 in is 0.0203 mm, 0.0007 in 0.0178 mm.
    for (x, n) in [("0.4008", 1), ("0.4007", 0)] {
        let p = format!(
            "G20 G90 G17\nT1 M6\nG15 H1\nS5000 M3\nG0 X-0.4 Y0.\nG56 Z0.2 H1\nG1 Z-0.04 F4.\nG2 X{x} Y0. I0.4 J0.\nG0 Z0.2\nM2\n"
        );
        let o = run("okuma", &p, None);
        assert_eq!(errors(&o).len(), n, "{x}: {:?}", o.report.issues);
    }
}

#[test]
fn arcs_that_the_control_refuses_or_a_parameter_decides_are_errors() {
    for arc in [
        "G2 X10. Y0. I5. J0. R5.", // R with a centre
        "G2 X10. I5.",             // one axis of the plane
        "G2 X10. Y0. R4.99",       // R under half the distance
        "G2 X10. Y0. R0.",         // no radius
        "G2 X0. Y0. R5.",          // R with no end point: no motion
        "G2 X10. Y0. I5. K1.",     // a centre word across the plane
        "G2 X0. Y0. Z-1. I5. J0.", // a helix of one turn
        "G2 Z-1. I5.",             // the same, with no end point
        "G2 X10. Y0.",             // no centre
    ] {
        refused(&format!("{arc} F100\n"), "arc");
    }
}

#[test]
fn g15_and_g16_select_the_work_offset() {
    let o = after_head("G15 H3\nG0 X5. Y5.\nG16 H4 X6. Y6.\nG0 X7. Y7.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(o.report.work_offsets, ["G15 H1", "G15 H3", "G16 H4"]);
    refused("G15\n", "work-offset");
    refused("G15 H1.5\n", "work-offset");
    refused("G16 H201\n", "work-offset");
    // The move after G15 is absolute.
    refused("G15 H2 G91 X1.\n", "work-offset");
    let o = after_head("G15 H2\nG91 G0 X1.\n");
    assert_eq!(errors(&o), [("work-offset", HEAD_LINES + 2)]);
    // With no G15 the control keeps the one used last: a warning.
    let o = run(
        "okuma",
        &format!("{}M2\n", HEAD.replace("G15 H1\n", "")),
        None,
    );
    assert!(
        rules(&o).contains(&("work-offset-unset", 5)),
        "{:?}",
        rules(&o)
    );
}

#[test]
fn h0_is_a_machine_position() {
    // Up to the tool change position and back: the tool is then taken to come down at X5.
    let o = after_head("G53\nG16 H0 Z300.\nG16 H0 X500. Y400.\nG56 H1\nG0 X5. Y5.\nZ5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(o.report.run.rapid_into_stock, 0);
    // G15 H0 keeps machine coordinates until the next G15.
    let o = after_head("G15 H0\nG0 Z300.\nX500. Y400.\nG15 H1\nG0 X5. Y5.\nZ5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    // A feed move or an arc there has no known path.
    refused("G15 H0 G1 X1. F100\n", "work-offset");
    refused("G16 H0 G2 X1. Y0. I0.5 J0.\n", "work-offset");
    // X and Y to a machine position with the tool in the stock.
    let o = after_head("G1 Z-1. F100\nG16 H0 G0 X500. Y400.\n");
    assert!(!o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn g56_is_the_tool_length_offset_and_not_a_work_offset() {
    // Z with no G56 since the start, a tool change, G53 or H0.
    let o = run(
        "okuma",
        &format!("{}M2\n", HEAD.replace("G56 Z5. H1", "Z5.")),
        None,
    );
    assert_eq!(errors(&o), [("tool-length", 7)]);
    for body in ["T2 M6\nG0 Z5.\n", "G53\nG0 Z6.\n", "G56 H0\nG0 Z6.\n"] {
        let o = after_head(body);
        assert_eq!(errors(&o), [("tool-length", HEAD_LINES + 2)], "{body}");
    }
    // A new G56 replaces the old one.
    let o = after_head("G0 Z20.\nT2 M6\nG0 X0. Y0. M3\nG56 H2 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(o.report.work_offsets, ["G15 H1"]);
    refused("G56 Z6.\n", "tool-length");
    refused("G15 G56 H1\n", "word-not-read");
}

#[test]
fn fanuc_words_do_not_get_their_fanuc_meaning() {
    refused("G54\n", "code-not-interpreted"); // the length offset of X on OSP
    refused("G43 H1 Z5.\n", "word-not-read"); // G43 cancels the 3-D offset on OSP
    refused("G28 G91 Z0.\n", "code-not-interpreted");
    refused("M98 P1000\n", "code-not-interpreted"); // oil mist on OSP
    refused("G53 G0 Z0.\n", "tool-length"); // no machine position on OSP
}

#[test]
fn what_is_not_read_is_an_error_and_moves_nothing() {
    for (body, rule) in [
        ("G81 X5. Y5. Z-5. R2. F100\n", "code-not-interpreted"),
        ("G11 X5. Y5. P30\n", "code-not-interpreted"),
        ("G101 X5.\n", "code-not-interpreted"),
        ("G0.1 X5.\n", "code-not-interpreted"),
        ("M201\n", "code-not-interpreted"),
        ("CALL O100\n", "macro"),
        ("CALL O100 Q2\n", "macro"),
        ("MODIN O100\n", "macro"),
        ("GOTO N10\n", "macro"),
        ("IF [V1 EQ 1] N10\n", "macro"),
        ("V1=5\n", "macro"),
        ("X=V1\n", "macro"),
        ("RTS\n", "macro"),
        ("G56 HA Z5.\n", "macro"),
        ("NLAP G0 X5.\n", "macro"),
        ("O200\n", "word-not-read"),
        ("$ X5.\n", "word-format"),
        ("G0 X5. ; Y5.\n", "word-format"),
        ("G0 X5,5\n", "word-format"),
        ("G0 X5. (not closed\n", "word-format"),
        ("G0 X5. X6.\n", "word-format"),
        ("G0 X5. A90.\n", "axis-not-simulated"),
        ("G0 X5. R1.\n", "word-not-read"),
        ("G0 G1 X5.\n", "codes-conflict"),
        ("G90 G91 X5.\n", "codes-conflict"),
        ("M3 M5\n", "codes-conflict"),
        ("G4 X5.\n", "dwell"),
        ("G30 X5.\n", "home"),
        ("G30\n", "home"),
        ("G20\n", "units-conflict"),
        ("T0\n", "tool-number"),
        ("G0 Z6\n", "no-decimal-point"),
        ("G41 D1\n", "cutter-comp"),
    ] {
        refused(body, rule);
    }
    // After a refused block no move is followed until a motion code and a position are given.
    let o = after_head("G81 X5. Y5. Z-5. R2. F100\nX10.\nG0 X0. Y0.\nZ5.\n");
    let want = [
        ("code-not-interpreted", HEAD_LINES + 1),
        ("no-motion-mode", HEAD_LINES + 2),
    ];
    assert_eq!(errors(&o), want);
    assert_eq!(h(&o.dexel, 5.0, 5.0), 0.0);
}

#[test]
fn modes_that_a_parameter_decides_must_be_given() {
    let without = |code: &str| {
        let head = HEAD.replace(code, "");
        let p = format!("{head}G1 X10. F100\nG2 X0. Y0. I-5. J0.\nM2\n");
        errors(&run("okuma", &p, None))
    };
    assert_eq!(without("G90 "), [("distance-unset", 6)]);
    assert_eq!(without("G17 "), [("plane-unset", 9)]);
    assert_eq!(without("G21 "), [("units-unset", 6)]);
    let o = run("okuma", &format!("{}M2\n", HEAD.replace("G0 ", "")), None);
    assert_eq!(errors(&o)[0], ("no-motion-mode", 6));
}

#[test]
fn an_arc_that_moves_z_needs_the_tool_length_offset_too() {
    // G18 and G19 arcs move Z, also when only the centre is given.
    for arc in ["G18 G2 K-3.", "G19 G2 K-3.", "G18 G3 I3.", "G19 G3 J3."] {
        let o = after_head(&format!("G53\n{arc} F100\n"));
        let want = [("tool-length", HEAD_LINES + 2)];
        assert_eq!(errors(&o), want, "{arc}: {:?}", o.report.issues);
        let o = after_head(&format!("{arc} F100\n"));
        assert_eq!(errors(&o), [], "{arc}: {:?}", o.report.issues);
    }
    // A flat arc in G17 does not move Z.
    let o = after_head("G53\nG2 I-3. F100\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
}

#[test]
fn a_code_is_not_rounded_to_one_that_is_run() {
    for body in [
        "G1.01 Z-1. F100\n",
        "G0.04 X5.\n",
        "G21.01\n",
        "G20.01\n",
        "G-0 X5.\n",
        "M5.01\n",
        "M2.04\n",
        "M29.99\n",
    ] {
        refused(body, "code-not-interpreted");
    }
    // Zeros after the point are the same number.
    let o = after_head("G01.00 X5. F100\nM05.0\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
}

#[test]
fn an_arc_block_with_only_r_is_refused() {
    for body in ["G2 R0.\n", "G3 R0 F100\n", "G2 R5.\n"] {
        let o = after_head(body);
        assert!(
            errors(&o).contains(&("arc", HEAD_LINES + 1)),
            "{body}: {:?}",
            o.report.issues
        );
    }
    // Under an arc code in force too, and not dropped beside G30.
    let o = after_head("G2 I-3. F100\nR0.\n");
    assert_eq!(errors(&o), [("arc", HEAD_LINES + 2)]);
    let o = after_head("G2 I-3. F100\nG30 P1 R5.\n");
    assert_eq!(errors(&o), [("word-not-read", HEAD_LINES + 2)]);
}

#[test]
fn g53_does_not_hide_a_kept_tapping_code() {
    // G53 is no machine position here, so its X runs under the G84 kept from T1 (#63).
    let d = gcode_sim::dialect::Dialect::by_name("okuma").unwrap();
    let text = format!("{HEAD}G84 X0. Y0. Z-5. R2. F100\nT2 M6\nG53 X5.\nM2\n");
    let p = gcode_sim::interp::interpret(&text, &d, &Default::default());
    assert!(p.cycled_tools.contains(&Some(2)), "{:?}", p.cycled_tools);
}

#[test]
fn m5_and_m6_come_after_the_move_of_their_block() {
    // The cut to X10 is made by T1 with the spindle on; M6 then brings T2.
    let o = after_head("G1 Z-1. F100\nX10. M5\nG0 Z5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    let o = after_head("G1 Z-1. F100\nX10.\nG0 Z20. T2 M6\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    let o = after_head("M5\nG1 Z-1. F100\n");
    assert!(!o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn a_skip_block_is_run_with_a_warning() {
    let o = after_head("/G0 X5.\n");
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert!(rules(&o).contains(&("block-skip", HEAD_LINES + 1)));
}

#[test]
fn the_report_names_the_pages_and_the_facts_load() {
    let mut cfg = config("okuma");
    cfg.facts_dir = Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/ncfacts"));
    let o = gcode_sim::run(&format!("{HEAD}M2\n"), "a.min", None, &cfg).unwrap();
    assert!(o.report.pass, "{:?}", o.report.issues);
    let s = o.report.control_sources.join("\n");
    for page in ["p.51", "p.317", "p.56", "p.32"] {
        assert!(s.contains(page), "{page}");
    }
}
