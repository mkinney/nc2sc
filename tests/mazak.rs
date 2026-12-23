//! The Mazak EIA/ISO control (#7): arcs, the G81 pattern and G54.1 work offsets with results known
//! by hand, and every refusal, each on a block added to a clean program. Provenance: our own
//! programs, written by hand; the pages are in `src/mazak.rs`.

mod common;

use std::path::PathBuf;

use common::{config, h, rules, run};
use gcode_sim::dialect::{Dialect, known_codes};
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome};

const HEAD: &str =
    "O1000 (OWN TEST)\nG21 G90 G17 G40 G80 G94\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0.\nG43 Z5. H1 M8\n";
/// The line of the first block after [`HEAD`].
const NEXT: usize = 8;

/// The errors of a run, as rule and line.
fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// Runs `blocks` after [`HEAD`].
fn after_head(blocks: &str) -> Outcome {
    run("mazak", &format!("{HEAD}{blocks}\nG80\nM30\n"), None)
}

fn clean(blocks: &str) -> Outcome {
    let o = after_head(blocks);
    assert_eq!(errors(&o), [], "{blocks}: {:?}", o.report.issues);
    o
}

fn refused(blocks: &str, rule: &'static str, line: usize) -> Outcome {
    let o = after_head(blocks);
    assert!(
        errors(&o).contains(&(rule, line)),
        "{blocks}: no {rule} on line {line} in {:?}",
        o.report.issues
    );
    assert!(!o.report.pass, "{blocks}");
    o
}

#[test]
fn arcs_with_a_centre_and_with_a_radius_cut_the_same() {
    // CW from (10,0) to (-10,0) passes (0,-10). I and J are from the start, in G90 and in G91.
    for arc in [
        "G2 X-10. Y0. I-10. J0.",
        "G2 X-10. Y0. R10.",
        "G91 G2 X-20. I-10.",
        // R is used when both are given (p.52): the centre here is wrong.
        "G2 X-10. Y0. R10. I3. J1.",
    ] {
        let o = clean(&format!("G1 Z-1. F200.\n{arc}\nG90 G0 Z5."));
        assert_eq!(h(&o.dexel, 0.05, -10.05), -1.0, "{arc}");
        assert_eq!(h(&o.dexel, 0.05, 10.05), 0.0, "{arc}");
    }
    // A negative R is the arc over 180 degrees: CW from (10,0) to (0,10) passes (0,-10).
    let o = clean("G1 Z-1. F200.\nG2 X0. Y10. R-10.\nG0 Z5.");
    assert_eq!(h(&o.dexel, -10.05, 0.05), -1.0);
    assert_eq!(h(&o.dexel, 7.05, 7.05), 0.0);
    // A full circle has a centre and no R.
    let o = clean("G1 Z-1. F200.\nG3 I-10.\nG0 Z5.");
    for (x, y) in [(0.05, 10.05), (-10.05, 0.05), (0.05, -10.05)] {
        assert_eq!(h(&o.dexel, x, y), -1.0, "{x} {y}");
    }
    assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0);
    refused("G1 Z-1. F200.\nG3 X10. Y0. R10.", "arc", NEXT + 1);
}

#[test]
fn a_full_circle_ignores_r_when_it_has_a_centre() {
    // p.52: R is used before I and J, but not when the end is the start.
    for arc in ["G2 X10. Y0. I-10. J0. R10.", "G3 I-10. R3."] {
        let o = clean(&format!("G1 Z-1. F200.\n{arc}\nG0 Z5."));
        for (x, y) in [(0.05, 10.05), (-10.05, 0.05), (0.05, -10.05)] {
            assert_eq!(h(&o.dexel, x, y), -1.0, "{arc} {x} {y}");
        }
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{arc}");
    }
    // A helix does not end at its start, and a K is no centre in G17: R is still an error there.
    for arc in ["G2 X10. Y0. Z-2. I-10. R10.", "G2 X10. Y0. K1. R10."] {
        refused(&format!("G1 Z-1. F200.\n{arc}"), "arc", NEXT + 1);
    }
}

#[test]
fn an_arc_whose_radii_differ_is_refused() {
    refused("G1 Z-1. F200.\nG3 X-10.2 Y0. I-10.", "arc-radius", NEXT + 1);
}

#[test]
fn a_g81_pattern_drills_each_position() {
    // G99: up to R between the holes; G98: up to the start level. The last block has no position.
    for (ret, back) in [("G99", 1.0), ("G98", 5.0)] {
        let p = format!("{ret} G81 X-10. Y-5. Z-4. R1. F100.\nX0.\nX10. Y5.\nG80");
        let o = clean(&p);
        for (x, y) in [(-10.0, -5.0), (0.0, -5.0), (10.0, 5.0)] {
            assert_eq!(h(&o.dexel, x + 0.05, y + 0.05), -4.0, "{ret} {x} {y}");
        }
        assert_eq!(h(&o.dexel, 10.05, -5.05), 0.0);
        let levels = tops("mazak", &format!("{HEAD}{p}\nM30\n"));
        assert_eq!(levels, [back, back], "{ret}");
    }
}

/// The Z levels of the rapid moves from one hole to the next.
fn tops(control: &str, program: &str) -> Vec<f64> {
    let d = Dialect::by_name(control).unwrap();
    let o = gcode_sim::interp::Options {
        chord_mm: 0.01,
        ..Default::default()
    };
    let moves = gcode_sim::interp::interpret(program, &d, &o).moves;
    let across = moves
        .iter()
        .filter(|m| m.cycle && m.from[0] != Some(m.to[0]));
    across.map(|m| m.to[2]).skip(1).collect()
}

#[test]
fn incremental_holes_repeat_and_l0_only_stores() {
    // R is from the start level (5 - 4 = 1) and Z from R (1 - 5 = -4); L3 makes three holes.
    let o = clean("G0 X-15. Y0.\nG91 G99 G81 X5. R-4. Z-5. L3 F100.\nG90 G80");
    for x in [-10.0, -5.0, 0.0] {
        assert_eq!(h(&o.dexel, x + 0.05, 0.05), -4.0, "{x}");
    }
    for x in [-15.0, 5.0] {
        assert_eq!(h(&o.dexel, x + 0.05, 0.05), 0.0, "{x}");
    }
    // L0 stores Z and R and drills nothing; the next position drills with them.
    let o = clean("G81 Z-4. R1. L0 F100.\nX0. Y5.");
    assert_eq!(h(&o.dexel, 10.05, 0.05), 0.0);
    assert_eq!(h(&o.dexel, 0.05, 5.05), -4.0);
    refused("G81 Z-4 R1. L0\nX0. Y5.", "no-decimal-point", NEXT);
}

#[test]
fn g54_1_offsets_are_named_in_the_report() {
    for (block, offset) in [
        ("G54.1 P7", "G54.1 P7"),
        ("G54.1 P300", "G54.1 P300"),
        ("G54.1", "G54.1 P1"),
        ("G54.1 P0", "G54.1 P1"),
    ] {
        let o = clean(&format!("{block}\nG0 X0. Y0.\nG1 Z-1. F100.\nG0 Z5."));
        assert_eq!(o.report.work_offsets, ["G54", offset], "{block}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0);
    }
    for block in ["G54.1 P301", "G54.1 P-1", "G54.1 P1.5", "G54.1 P7 P301"] {
        refused(block, "work-offset", NEXT);
    }
}

#[test]
fn a_dwell_does_not_move_x() {
    let o = clean("G1 Z-1. F100.\nG4 X2.\nG1 Y5.\nG0 Z5.");
    assert_eq!(h(&o.dexel, 10.05, 4.05), -1.0);
    assert_eq!(h(&o.dexel, 2.05, 4.05), 0.0);
}

#[test]
fn a_code_outside_the_list_is_an_error_and_its_block_does_not_move() {
    for code in [
        "G5 P2",
        "G5.1 Q1",
        "G10 L2 P1",
        "G12",
        "G16",
        "G31",
        "G33",
        "G44 H1",
        "G51 P2.",
        "G51.1",
        "G52",
        "G54.2 P1",
        "G60",
        "G65 P9000",
        "G66 P9000",
        "G68 R30.",
        "G6.2",
        "G7.1",
        "G77",
        "G87 R-5.",
        "G92",
        "G96",
        "G101",
        "G2.1",
        "G115",
    ] {
        let p = format!("G1 Z-1. F100.\n{code} X0. Y0. Z-3.");
        let o = refused(&p, "code-not-interpreted", NEXT + 1);
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{code}");
        assert_eq!(h(&o.dexel, 5.05, 0.05), 0.0, "{code}");
    }
    for code in [
        "M10",
        "M53",
        "M96 P100",
        "M97",
        "M198 P1",
        "M200",
        "M998 (Q1)",
    ] {
        refused(code, "code-not-interpreted", NEXT);
    }
    for code in ["M98 P2000", "M99"] {
        refused(code, "subprogram", NEXT);
    }
}

#[test]
fn cutter_compensation_is_an_error_and_the_path_is_as_programmed() {
    // D1 is in the tool table (6 mm), so other controls would offset this path by 3 mm.
    for code in ["G41", "G42"] {
        let p = format!("G1 Z-1. F100.\n{code} D1 G1 X0.\nY10.\nG40 G1 X10.\nG0 Z5.");
        let o = refused(&p, "cutter-comp", NEXT + 1);
        for (x, top) in [(-4.05, 0.0), (-2.05, -1.0), (2.05, -1.0), (4.05, 0.0)] {
            assert_eq!(h(&o.dexel, x, 5.05), top, "{code} {x}");
        }
    }
}

#[test]
fn a_code_with_more_than_one_decimal_is_not_rounded_to_one_that_is_read() {
    // G1.04 is not G1, and M30.01 does not end the program: the next block still runs.
    let o = refused("G1.04 Z-2.\nX0.", "code-not-interpreted", NEXT);
    assert_eq!(h(&o.dexel, 10.05, 0.05), 0.0);
    assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0);
    let o = refused("M30.01\nG1 Z-1. F100.", "code-not-interpreted", NEXT);
    assert_eq!(h(&o.dexel, 10.05, 0.05), -1.0);
    refused("G54.12 P7", "code-not-interpreted", NEXT);
    // However small the rest is, also when it is lost in a floating-point number.
    for code in ["M30.00000001", "M30.00000000000000000000001", "M2.001"] {
        let o = refused(
            &format!("{code}\nG1 Z-1. F100."),
            "code-not-interpreted",
            NEXT,
        );
        assert_eq!(h(&o.dexel, 10.05, 0.05), -1.0, "{code}");
    }
    clean("G1.0 Z-1.0 F100.\nG54.10 P7\nG00. Z5.");
    clean("G01 Z-1.0 F100.\nG00 Z5.\nM05");
}

#[test]
fn a_refused_motion_code_is_not_run_as_the_motion_before_it() {
    // G87 and G2.1 stay in force: the X block after them is not a G1.
    for code in ["G87 X5. Z-3. R-5.", "G2.1 X5. Y5. I2. P1", "G120 X5."] {
        let o = refused(
            &format!("G1 Z-1. F100.\n{code}\nX-10. Y0."),
            "code-not-interpreted",
            NEXT + 1,
        );
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{code}");
    }
}

#[test]
fn what_the_facts_leave_open_is_an_error() {
    for (blocks, rule) in [
        ("G1 X0.,R5. F100.\nY5.", "not-simulated"),
        ("G1 X0. ,C2. F100.\nY5.", "not-simulated"),
        ("G90 G0 X0. G91 Y5.", "distance-mixed"),
        ("G0 X5. G91", "distance-mixed"),
        ("G1 G81 X0. Y0. Z-1. R1.", "motion-codes"),
        ("G0 G1 X0.", "motion-codes"),
        ("G50.1 G0 X0.", "motion-codes"),
        // Two machine moves, or a dwell with a code that moves.
        ("G28 G53 Z-2.", "motion-codes"),
        ("G28 G30 Z6.", "motion-codes"),
        ("G4 G0 G1 X2.", "motion-codes"),
        ("G4 G1 X2.", "motion-codes"),
        ("G4 G91 G53 X5.", "motion-codes"),
        ("G4 G28 Z6.", "motion-codes"),
        ("G4 G50.1 X0.", "motion-codes"),
        ("G91 G53 G0 Z0.", "machine-move"),
        ("G28", "machine-move"),
        ("G81 X0. Y0. Z-1. R1. K2.", "cycle"),
        ("G81 X0. Y0. Z-1. R1. D2.", "cycle"),
        ("G81 X0. Y0. Z-1. R1. M1", "cycle"),
        ("G81 X0. Y0. Z-1. R1. L0", "cycle"),
        ("G81 X0. Y0. Z-1. R1. L-2", "cycle"),
        ("G81 X0. Y0. Z-1. R1. L1.5", "cycle"),
        ("G81 Z-1. R1.", "cycle"),
        ("G81 X0. Y0. Z-1. R8.", "cycle"),
        ("G1 X5 F100.", "no-decimal-point"),
        ("T0101", "tool-word"),
        ("T12345678 M6", "tool-word"),
        ("T1 T2 M6", "tool-word"),
        ("T1.5 M6", "tool-word"),
        ("12.5 30 40.", "word-format"),
        ("#100=5.", "macro"),
        ("G0 X0. A90.", "axis-not-simulated"),
    ] {
        refused(blocks, rule, NEXT);
    }
}

#[test]
fn a_held_cycle_block_drills_nothing_and_its_data_stay() {
    let o = refused("G81 Z-4. R1. F100.\nX0. Y5.", "cycle", NEXT);
    assert_eq!(errors(&o).len(), 1, "{:?}", o.report.issues);
    assert_eq!(h(&o.dexel, 10.05, 0.05), 0.0);
    assert_eq!(h(&o.dexel, 0.05, 5.05), -4.0);
}

#[test]
fn the_tool_is_not_known_after_a_t_word_with_an_offset() {
    let o = refused("T0202 M6\nG0 X0. Y0. Z5.\nG1 Z-1. F100.", "tool-word", NEXT);
    assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0);
}

#[test]
fn a_mirror_cancel_is_not_a_move() {
    let o = clean("G1 Z-1. F100.\nG50.1 X0. Y0.\nG0 Z5.");
    assert_eq!(h(&o.dexel, 5.05, 0.05), 0.0);
}

#[test]
fn the_power_on_modes_are_not_guessed() {
    let p = |modes: &str| {
        format!("G21 {modes}\nT1 M6\nM3\nG0 X10. Y0.\nZ5.\nG2 X-10. R10. F100.\nM30\n")
    };
    assert_eq!(errors(&run("mazak", &p("G90 G17"), None)), []);
    let o = run("mazak", &p("G17"), None);
    assert_eq!(errors(&o), [("distance-unset", 4)]);
    let o = run("mazak", &p("G90"), None);
    assert_eq!(errors(&o), [("plane-unset", 6)]);
    // The X before the first G90 of the program is in the power-on mode too.
    let o = run("mazak", "G21 G17\nT1 M6\nM3\nG0 X10. G90\nM30\n", None);
    assert_eq!(errors(&o), [("distance-unset", 4)]);
}

#[test]
fn g49_is_a_warning_on_the_tool_length() {
    let o = clean("G0 Z50.\nG49\nG91 G28 Z0.\nG90 G53 G0 X0. Y0.");
    assert!(rules(&o).contains(&("length-cancel", NEXT + 1)));
}

#[test]
fn a_conversational_program_is_refused() {
    // Our own lines in the style of a table of units: no block of them is EIA/ISO.
    let table = "UNIT 1 DRILL DIA 5. DEPTH 4.\nSEQ 1 X 0. Y 0. Z 0.\n1 5. 4. 0.\n";
    let o = run("mazak", table, None);
    assert_eq!(errors(&o), [("macro", 1), ("macro", 2), ("word-format", 3)]);
    assert!(!o.report.pass);
}

#[test]
fn every_code_that_is_read_has_a_fact() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/ncfacts");
    let d = Dialect::by_name("mazak").unwrap();
    let known = known_codes(&dir, &d).unwrap();
    let facts = Config {
        facts_dir: Some(dir),
        ..config("mazak")
    };
    for (letter, count) in [('G', 1100), ('M', 1000)] {
        for n in 0..count {
            let code = match n % 10 {
                0 => format!("{letter}{}", n / 10),
                t => format!("{letter}{}.{t}", n / 10),
            };
            let o = gcode_sim::run(&format!("{HEAD}{code}\n"), "test.nc", None, &facts).unwrap();
            let line = (o.report.issues.iter())
                .any(|i| i.line == NEXT && i.text.contains("is not read for this control"));
            assert_eq!(!line, known.contains(&(letter, n)), "{code}");
            let warned = rules(&o).iter().any(|r| r.0 == "code-not-in-facts");
            assert!(!warned, "{code}: {:?}", o.report.issues);
        }
    }
}
