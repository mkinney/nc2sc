//! The Mach3 and Mach4 dialects (#4): arc centres in both modes, the drilling cycles, and an error
//! for what a setting of the control decides. Provenance: our own programs, with results known by
//! hand; the rules are those of `data/ncfacts/mach3.jsonl` and `mach4.jsonl`.

mod common;

use common::{config, h, run};
use gcode_sim::Outcome;
use gcode_sim::interp::{Move, MoveKind};
use gcode_sim::issue::Severity;

const BOTH: [&str; 2] = ["mach3", "mach4"];
/// T1 is a 6 mm flat end mill, T2 a 6 mm ball, T4 a 5 mm drill.
const HEAD: &str = "G21 G90 G17 G94\nT2 M6\nM3 S1000\nG0 X10 Y5 Z5\n";

fn of(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter().filter(|i| i.severity == severity);
    all.map(|i| (i.rule, i.line)).collect()
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    of(o, Severity::Error)
}

/// The errors of [`HEAD`] with these lines after it (the first is line 5).
fn errors_of(control: &str, lines: &str) -> Vec<(&'static str, usize)> {
    errors(&run(control, &format!("{HEAD}{lines}\nM30\n"), None))
}

#[test]
fn arcs_run_with_absolute_and_with_incremental_centres() {
    // Clockwise from (10,5) to (-10,5) round (0,5): the ball passes (0,-5).
    for control in BOTH {
        for arc in [
            "G90.1\nG2 X-10 Y5 I0 J5",
            "G91.1\nG2 X-10 Y5 I-10 J0",
            "G91.1\nG2 X-10 Y5 R10",
        ] {
            let p = format!("{HEAD}G1 Z-1 F200\n{arc}\nG0 Z5\nM30\n");
            let o = run(control, &p, None);
            assert_eq!(errors(&o), [], "{control} {arc}: {:?}", o.report.issues);
            assert!((h(&o.dexel, 0.05, -5.05) + 1.0).abs() < 0.01, "{control}");
            assert_eq!(h(&o.dexel, 0.05, 15.05), 0.0, "{control} {arc}");
        }
    }
}

#[test]
fn an_arc_centre_with_no_stated_mode_is_an_error() {
    for control in BOTH {
        let lines = "G1 Z-1 F200\nG2 X-10 Y5 I-10 J0\nG3 X10 Y5 I10 J0\nG0 Z5";
        assert_eq!(errors_of(control, lines), [("arc-centre-mode", 6)]);
        // An R arc reads the same in both modes.
        assert_eq!(errors_of(control, "G2 X-10 Y5 R10 F200"), []);
    }
}

#[test]
fn arcs_that_can_be_read_in_two_ways_are_errors() {
    for control in BOTH {
        for arc in [
            "G91.1 G2 X-10 Y5 I-10 J0 R10 F200",
            "G90.1 G2 X-10 Y5 J5 F200",
            // An arc that does not end on its circle.
            "G91.1 G2 X-10.2 Y5 I-10 J0 F200",
            "G91.1 G2 X-10 Y5 I-10 J0 P2 F200",
        ] {
            assert_eq!(errors_of(control, arc).len(), 1, "{control} {arc}");
        }
    }
    // Mach4 needs both end points of the plane (p.15); Mach3 does not say so.
    let full = "G91.1 G2 I-10 J0 F200";
    assert_eq!(errors_of("mach3", full), []);
    assert_eq!(errors_of("mach4", full), [("arc", 5)]);
    assert_eq!(errors_of("mach4", "G91.1 G2 X10 Y5 I-10 J0 F200"), []);
}

#[test]
fn drilling_cycles_cut_each_hole() {
    for control in BOTH {
        for cycle in ["G81 X5 Y5 Z-6 R1 F100", "G83 X5 Y5 Z-6 R1 Q2 F100"] {
            let p =
                format!("G21 G90 G17\nT4 M6\nM3 S1000\nG0 X0 Y0 Z5\nG98 {cycle}\nX-5\nG80\nM30\n");
            let o = run(control, &p, None);
            assert_eq!(errors(&o), [], "{control} {cycle}: {:?}", o.report.issues);
            assert_eq!(of(&o, Severity::Warning), [], "{control} {cycle}");
            for x in [5.05, -4.95] {
                assert!(h(&o.dexel, x, 5.05) < -5.9, "{control} {cycle}");
            }
        }
    }
}

#[test]
fn g98_returns_to_the_higher_level_on_mach3_and_to_the_start_level_on_mach4() {
    // The cycle starts at Z1, below its R of Z2.
    let p = "G21 G90 G17\nT4 M6\nM3\nG0 X0 Y0 Z1\nG98 G81 Z-2 R2 F100\nG80\nG0 X9\nM30\n";
    for (control, z) in [("mach3", 2.0), ("mach4", 1.0)] {
        let d = gcode_sim::dialect::Dialect::by_name(control).unwrap();
        let o = gcode_sim::interp::Options {
            chord_mm: 0.002,
            ..Default::default()
        };
        let program = gcode_sim::interp::interpret(p, &d, &o);
        assert_eq!(program.moves.last().unwrap().to[2], z, "{control}");
    }
}

#[test]
fn a_cycle_with_no_stated_return_level_is_a_warning() {
    for control in BOTH {
        let o = run(control, &format!("{HEAD}G81 Z-2 R1 F100\nG80\nM30\n"), None);
        assert_eq!(errors(&o), []);
        assert_eq!(of(&o, Severity::Warning), [("cycle", 5)], "{control}");
    }
}

#[test]
fn what_the_facts_do_not_cover_is_an_error() {
    for (line, rule) in [
        ("M98 P100", "subprogram"),
        ("M98 (part.tap)", "subprogram"),
        ("M99", "subprogram"),
        ("M47", "subprogram"),
        ("G87 Z-2 R1 F100", "code-not-interpreted"),
        ("G91 G98 G81 X1 Z-2 R1 F100", "cycle"),
        ("G98 G81 Z-2 R1 F100\nG83 X5 Q1", "cycle"),
        ("G12 I5 F100", "code-not-interpreted"),
        ("G28.1 Z0", "code-not-interpreted"),
        ("G31 Z-2 F100", "code-not-interpreted"),
        ("G41 D1", "cutter-comp"),
        ("G16", "not-simulated"),
        ("G59 P0", "not-simulated"),
        ("G92.3", "code-not-interpreted"),
        ("G65 P100 X5", "code-not-interpreted"),
        ("#1=5", "macro"),
    ] {
        for control in BOTH {
            let found = errors_of(control, line);
            assert!(found.iter().any(|r| r.0 == rule), "{control} {line}");
        }
    }
    for line in ["G74 Z-2 R1 F100", "G98 G83 Z-2 R1 F100"] {
        assert!(!errors_of("mach3", line).is_empty(), "{line}");
        assert!(errors_of("mach4", line).is_empty(), "{line}");
    }
    // Fine boring moves the tool aside at the bottom (Mach4 p.68), so no straight retract stands
    // for it, and the holes of the next blocks are not run either.
    for control in BOTH {
        for line in ["G98 G76 X1 Y1 Z-3 R1 I2 J0 F100", "G98 G76 Z-3 R1 F100"] {
            let o = run(control, &format!("{HEAD}{line}\nX3\nG80\nM30\n"), None);
            assert_eq!(errors(&o), [("code-not-interpreted", 5)], "{control}");
            assert_eq!(o.report.run.moves, 1, "{control} {line}");
        }
    }
    // Rigid tapping is a cycle of Mach4 (p.67), and G81.5 is a cycle of neither.
    assert_eq!(errors_of("mach4", "G98 G84.2 Z-2 R1 F100"), []);
    for (control, line) in [
        ("mach3", "G98 G84.2 Z-2 R1 F100"),
        ("mach3", "G98 G81.5 Z-2 R1 F100"),
        ("mach4", "G98 G81.5 Z-2 R1 F100"),
    ] {
        let found = errors_of(control, line);
        assert_eq!(found, [("code-not-interpreted", 5)], "{control} {line}");
    }
}

#[test]
fn the_axis_words_of_an_offset_are_no_move() {
    for control in BOTH {
        for (line, rule) in [
            ("G10 L2 P1 X0 Y0 Z-5", "not-simulated"),
            ("G51 X2 Y2", "not-simulated"),
            ("G52 X1 Z-5", "not-simulated"),
            ("G68 X0 Y0 R45", "not-simulated"),
            ("G92 X0 Y0 Z-5", "not-simulated"),
            ("G12 I5 F100\nX0", "code-not-interpreted"),
        ] {
            // G0 is in force: run as a move, Z-5 would be a rapid into the stock.
            let o = run(control, &format!("{HEAD}{line}\nM30\n"), None);
            assert_eq!(errors(&o), [(rule, 5)], "{control} {line}");
            assert_eq!(o.report.run.moves, 1, "{control} {line}");
        }
    }
}

#[test]
fn mach3_reads_g70_and_g71_as_units() {
    // 0.1 in is 2.54 mm.
    let cut = "G90 G17\nT1 M6\nM3\nG0 X0 Y0 Z1\nG1 Z-0.1 F10\nG0 Z1\nM30\n";
    let o = run("mach3", &format!("G70\n{cut}"), None);
    assert_eq!(errors(&o), []);
    assert!((h(&o.dexel, 0.05, 0.05) + 2.54).abs() < 1e-6);
    let o = run("mach3", &format!("G71\n{cut}"), None);
    assert_eq!(errors(&o), []);
    assert!((h(&o.dexel, 0.05, 0.05) + 0.1).abs() < 1e-6);
    // Mach4 has neither.
    assert!(!errors(&run("mach4", &format!("G70\n{cut}"), None)).is_empty());
}

#[test]
fn slash_comments_are_comments_on_mach3_and_an_error_on_mach4() {
    for line in ["// G0 Z-5", "//G0 Z-5", "G0 Z4 // Z-5"] {
        assert_eq!(errors_of("mach3", line), [], "{line}");
        assert!(!errors_of("mach4", line).is_empty(), "{line}");
    }
    assert_eq!(errors_of("mach3", "% G0 Z-5"), []);
    // A tool comment there still stops an assumed drill angle (#54).
    let tap = "(T8 drill - DRILL D6)\nG21 G90 G17\n// T8 M6 tap\nT8 M6\nM3\nG0 X0 Y0 Z5\nG1 Z-1 F100\nM30\n";
    let mut cfg = config("mach3");
    cfg.assumed.drill = Some(118.0);
    let o = gcode_sim::run(tap, "t.nc", None, &cfg).unwrap();
    assert!(errors(&o).iter().any(|r| r.0 == "tool-comments-disagree"));
}

#[test]
fn the_x_of_a_mach4_dwell_is_a_time() {
    for time in ["X500", "U500", "P500"] {
        let o = run("mach4", &format!("{HEAD}G4 {time}\nM30\n"), None);
        assert_eq!(errors(&o), [], "{time}");
        assert_eq!(o.report.run.moves, 1);
    }
    // U is an axis in each other block, and on Mach3.
    assert_eq!(
        errors_of("mach4", "G1 U5 F100"),
        [("axis-not-simulated", 5)]
    );
    let u = errors_of("mach3", "G4 P1 U500");
    assert_eq!(u, [("axis-not-simulated", 5)]);
    // Another G code in the block is not allowed, so its move is not dropped in silence.
    for line in ["G4 G1 X10 F100", "G1 G4 P500", "G4 P500 G91"] {
        assert_eq!(errors_of("mach4", line), [("not-simulated", 5)], "{line}");
    }
}

#[test]
fn a_second_tool_beside_m6_on_mach4_is_an_error() {
    // T1 is staged, and T5 is beside M6: a setting decides which of them is loaded.
    assert_eq!(errors_of("mach4", "T1\nT5 M6"), [("tool-change", 6)]);
    assert_eq!(errors_of("mach3", "T1\nT5 M6"), []);
    for fine in ["T1\nT1 M6", "T1\nM6", "T1 M6\nT5 M6"] {
        assert_eq!(errors_of("mach4", fine), [], "{fine}");
    }
    // The loaded tool (T2 in HEAD) selected in a block of its own is a selection too: with the T
    // beside M6 as the next tool, M6 loads T2 and not T1 (p.83).
    assert_eq!(errors_of("mach4", "T2\nT1 M6"), [("tool-change", 6)]);
    assert_eq!(errors_of("mach3", "T2\nT1 M6"), []);
    // So is one that an M6 has loaded since.
    for lines in ["T1\nT1 M6\nT5 M6", "T1\nM6\nT5 M6"] {
        assert_eq!(errors_of("mach4", lines), [("tool-change", 7)], "{lines}");
    }
    // Each tool selected before its own M6 has one reading only.
    assert_eq!(errors_of("mach4", "T1\nT1 M6\nT5\nT5 M6"), []);
}

#[test]
fn the_x_of_a_mach4_dwell_does_not_run_the_kept_cycle() {
    // T1 is loaded with G81 in force: the X of a dwell drills no hole with it on Mach4.
    let p = format!("{HEAD}G98 G81 Z-2 R1 F100\nT1 M6\nG4 X500\nG80\nM30\n");
    for (control, cycled) in [("mach4", false), ("mach3", true)] {
        let tools = run(control, &p, None).program.cycled_tools;
        assert!(tools.contains(&Some(2)), "{control}");
        assert_eq!(tools.contains(&Some(1)), cycled, "{control}");
    }
}

#[test]
fn a_peck_that_is_not_positive_is_an_error_in_each_block_of_the_cycle() {
    // Mach3 p.129 and p.131, Mach4 p.57.
    for control in BOTH {
        for g in ["G73", "G83"] {
            let start = format!("G98 {g} Z-2 R1 Q1 F100");
            assert_eq!(errors_of(control, &format!("{start}\nX15")), []);
            assert_eq!(errors_of(control, &format!("{start}\nX15 Q2")), []);
            for q in ["Q-1", "Q0"] {
                let later = errors_of(control, &format!("{start}\nX15 {q}"));
                assert_eq!(later, [("cycle", 6)], "{control} {g} {q}");
                let first = errors_of(control, &format!("G98 {g} Z-2 R1 {q} F100"));
                assert_eq!(first, [("cycle", 5)], "{control} {g} {q}");
                // Given in a block that drills nothing, it holds for the next hole.
                let alone = errors_of(control, &format!("{start}\n{q}\nX15"));
                assert_eq!(alone, [("cycle", 7)], "{control} {g} {q}");
            }
        }
        // The Q of another cycle is no peck.
        assert_eq!(errors_of(control, "G98 G81 Z-2 R1 Q0 F100"), []);
    }
    // Mach3 needs a Q by the first hole. The code in a block before it, with no axis word, is an
    // error of its own (Using Mach3Mill p.10-26, #138).
    let late = "G98 G83 F100\nX15 Z-2 R1";
    let alone = ("cycle-no-axis", 5);
    assert_eq!(errors_of("mach3", late), [alone, ("cycle", 6)]);
    assert_eq!(errors_of("mach3", &format!("{late} Q1")), [alone]);
    // The Q of M66 is a time (Mach4 p.85).
    let wait = "G98 G83 Z-2 R1 Q1 F100\nM66 P1 L3 Q0\nX15";
    assert_eq!(errors_of("mach4", wait), []);
}

#[test]
fn a_tap_goes_back_to_r_at_feed() {
    // Rigid tapping gears Z to the spindle (Mach4 p.67), so it cannot come out at rapid.
    for (control, g) in [
        ("mach3", "G84"),
        ("mach4", "G84"),
        ("mach4", "G74"),
        ("mach4", "G84.2"),
        ("mach4", "G84.3"),
    ] {
        let p = format!("{HEAD}G99 {g} Z-2 R1 F100\nX15\nG80\nM30\n");
        let o = run(control, &p, None);
        assert_eq!(errors(&o), [], "{control} {g}");
        let up = |m: &&Move| m.from[2] == Some(-2.0) && m.to[2] == 1.0;
        let kinds: Vec<_> = o.program.moves.iter().filter(up).map(|m| m.kind).collect();
        assert_eq!(kinds, [MoveKind::Feed; 2], "{control} {g}");
    }
}

#[test]
fn a_dwell_with_no_time_is_an_error() {
    // Mach3 needs P (p.122), Mach4 P, X or U (p.17).
    for (control, line) in [("mach3", "G4"), ("mach3", "G4 X10"), ("mach4", "G4")] {
        let found = errors_of(control, line);
        assert_eq!(found, [("word-format", 5)], "{control} {line}");
    }
    for control in BOTH {
        assert_eq!(errors_of(control, "G4 P500"), []);
    }
}

#[test]
fn a_g59_with_p_is_a_work_offset_of_its_own() {
    for control in BOTH {
        let o = run(control, &format!("{HEAD}G59 P7\nG59 P8\nM30\n"), None);
        assert_eq!(o.report.work_offsets, ["G59 P7", "G59 P8"], "{control}");
    }
}
