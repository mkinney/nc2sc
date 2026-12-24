//! The blocks that Grbl refuses as a whole, and the offset codes that move nothing (#3).
//! Provenance: our own programs, with results known by hand; the rules are those of
//! `data/ncfacts/grbl.jsonl` and `grblhal.jsonl`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

/// T2 is a 6 mm ball. The head has 5 lines and one move; the tool is over X5 Y0.
const GRBL: &str = "G21 G90 G17 G94\nT2\nM3 S1000\nF100\nG0 X5 Y0 Z5\n";
const HAL: &str = "G21 G90 G17\nT2 M6\nM3 S1000\nF100\nG0 X5 Y0 Z5\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_tool_length_offset_moves_nothing() {
    for (control, head) in [("grbl", GRBL), ("grblhal", HAL)] {
        let p = format!("{head}G1 Z-1\nG43.1 Z-3\nG0 Z5\nM30\n");
        let o = run(control, &p, None);
        assert_eq!(errors(&o), [("not-simulated", 7)], "{control}");
        assert!(near(h(&o.dexel, 5.05, 0.05), -1.0), "{control}");
        // An offset of zero is clean, and no move to Z0 either.
        let p = format!("{head}G1 Z-1\nG43.1 Z0\nG1 X0\nG49\nG0 Z5\nM30\n");
        let o = run(control, &p, None);
        assert_eq!(errors(&o), [], "{control}");
        assert!(near(h(&o.dexel, 0.05, 0.05), -1.0), "{control}");
    }
    // grblHAL's other offsets and its scale: each is an error, and none cuts.
    for line in ["G43.2 Z-3", "G92 Z-3", "G10 L2 P1 Z-3", "G51 Z-3"] {
        let p = format!("{HAL}G1 Z-1\n{line}\nG0 Z5\nM30\n");
        let o = run("grblhal", &p, None);
        assert!(!errors(&o).is_empty(), "{line}");
        assert!(near(h(&o.dexel, 5.05, 0.05), -1.0), "{line}");
    }
    let p = format!("{HAL}G1 Z-1\nG0 X0 G43.1 Z0\nG0 Z5\nM30\n");
    assert_eq!(errors(&run("grblhal", &p, None)), [("not-simulated", 7)]);
}

#[test]
fn grbl_refuses_each_invalid_block_and_cuts_nothing_of_it() {
    for line in [
        // Arcs: no end word in the plane, no centre word in the plane, R with a centre.
        "G2",
        "G2 I-5 J0",
        "G2 Z-2 I-5 J0",
        "G2 X-5 Y0",
        "G2 X-5 Y0 K1",
        "G18 G2 Y5 I-5",
        "G2 X-5 Y0 R5 I-5",
        "G2 X0 Y0 I-5 P2",
        // Two codes of one modal group.
        "G0 G1 X0",
        "G1 G1 X0",
        "G90 G91 X0",
        "G17 G18 X0",
        "G20 G21 X0",
        "G54 G55 X0",
        "M3 M5 X0",
        "M7 M8 X0",
        // Two codes that take the axis words, or none.
        "G0 G28 X0",
        "G1 G43.1 Z0",
        "G1 G49 X0",
        "G49 X0",
        "G43.1",
        "G43.1 X0",
        "G80 X0",
        "G92",
        // Words that nothing uses, are there twice, or have a wrong or missing value.
        "X0 P1",
        "X0 I1",
        "X0 R1",
        "X0 L2",
        "X0 X1",
        "X0 F-1",
        "X0 F0",
        "X0 N10000000",
        "G1.04 X0",
        "G4 X0",
        "G10 L2 X0",
        "G93 X0",
    ] {
        let p = format!("{GRBL}G1 Z-1\n{line}\nG0 Z5\nM30\n");
        let o = run("grbl", &p, None);
        assert_eq!(errors(&o), [("block-refused", 7)], "{line}");
        assert_eq!(o.report.run.moves, 3, "{line}");
    }
    // G53 on an arc, and a feed move before any F.
    let p = format!("{GRBL}G2 X-5 Y0 I-5\nG53 X0\nG0 Z5\nM30\n");
    assert_eq!(errors(&run("grbl", &p, None)), [("block-refused", 7)]);
    let p = "G21 G90\nT2\nM3\nG0 X5 Y0 Z5\nG1 Z-1\nM30\n";
    assert_eq!(errors(&run("grbl", p, None)), [("block-refused", 5)]);
}

#[test]
fn grbl_runs_the_valid_blocks_near_those() {
    for line in [
        "G2 X5 I-5",
        "G2 X-5 Y0 R5",
        "G18 G2 X-5 Z-1 R20",
        "G17 G90 G1 X0 G54 G94 M3 M8",
        "G53 G0 Z0",
        "G28 G91 Z0",
        "G4 P0.5",
        "G93 G1 X0 F2",
        "N10 T2 X0",
        "G1",
        "G80",
    ] {
        let p = format!("{GRBL}G1 Z-1\n{line}\nM30\n");
        let o = run("grbl", &p, None);
        assert_eq!(errors(&o), [], "{line}: {:?}", o.report.issues);
    }
}

#[test]
fn a_refused_block_changes_no_mode_and_no_unit() {
    // Each line names G20 or G91; after it Z-0.1 is still 0.1 mm below zero.
    for (line, rule) in [
        ("G20 G81", "not-on-control"),
        ("G20 G0 G1", "block-refused"),
        ("G20 X#1", "macro"),
        ("G20 X0 Y", "word-format"),
        ("G20 X0 A1", "axis-not-simulated"),
        ("G20 T2 M6", "not-on-control"),
        ("G91 G2 X-10 Y0 R1", "arc"),
        ("G91 G2 X-10 Y0 I-4", "arc-radius"),
        ("G91 G2 X0 Y0 R1", "arc"),
    ] {
        let p = format!("{GRBL}{line}\nG1 Z-0.1\nG0 Z5\nM30\n");
        let o = run("grbl", &p, None);
        assert_eq!(errors(&o), [(rule, 6)], "{line}");
        assert!(near(h(&o.dexel, 5.05, 0.05), -0.1), "{line}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{line}");
    }
}

#[test]
fn the_unit_of_a_refused_block_does_not_size_the_tool_of_its_comment() {
    // T7 is in no tool table, so its comment gives its diameter: 1 mm, not 1 inch.
    for line in ["G20 G2 X1 R0.1 F100", "G20 G0 G1"] {
        let p = format!(
            "G21 G90\nT7\nM3 S1000\nF100\nG0 X0 Y0 Z5\n{line} (T7 - FLAT END MILL D1)\nG1 Z-1\nM30\n"
        );
        let o = run("grbl", &p, None);
        assert_eq!(errors(&o).len(), 1, "{line}: {:?}", o.report.issues);
        assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0, "{line}");
        assert_eq!(h(&o.dexel, 2.05, 0.05), 0.0, "{line}");
    }
    // The unit of a block that runs still holds for its own comment.
    let p =
        "G21 G90\nT7\nM3 S1000\nF100\nG0 X0 Y0 Z5\nG1 Z-1\nG20 (T7 - FLAT END MILL D0.5)\nM30\n";
    assert_eq!(h(&run("grbl", p, None).dexel, 6.05, 0.05), -1.0);
}

#[test]
fn the_report_does_not_name_the_work_offset_of_a_refused_arc() {
    // In G91, so that the arc is known to be impossible in any work offset (#141).
    let p = format!("{GRBL}G54\nG55 G91 G2 X-10 R1\nM30\n");
    let o = run("grbl", &p, None);
    assert_eq!(errors(&o), [("arc", 7)]);
    assert_eq!(o.report.work_offsets, ["G54"]);
}

#[test]
fn grbl_starts_in_g0() {
    let p = "G21 G90\nT1\nM3 S1000\nX0 Y0 Z5\nG1 Z-1 F100\nG0 Z5\nM30\n";
    let o = run("grbl", p, None);
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0);
    // G80 leaves no motion mode in force.
    let p = "G21 G90\nT1\nM3\nG80\nX0 Y0 Z5\nM30\n";
    assert_eq!(errors(&run("grbl", p, None)), [("block-refused", 5)]);
}

#[test]
fn the_tool_of_a_refused_block_does_not_cut_the_moves_before_it() {
    // T2 is a 6 mm ball, T1 a 6 mm flat: the plunge before the first T is by T1.
    let p = "G21 G90\nM3 S1000\nF100\nG0 X0 Y0 Z5\nG1 Z-1\nT2 G2 X10 R1\nT1\nG0 Z5\nM30\n";
    let o = run("grbl", p, None);
    assert_eq!(errors(&o), [("arc", 6)]);
    assert_eq!(h(&o.dexel, 2.05, 0.05), -1.0);
}

#[test]
fn an_axis_that_is_not_there_stops_the_whole_block() {
    let p = format!("{GRBL}G1 Z-1\nG1 X0 A1\nG0 Z5\nM30\n");
    let o = run("grbl", &p, None);
    assert_eq!(errors(&o), [("axis-not-simulated", 7)]);
    assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0);
    assert!(near(h(&o.dexel, 5.05, 0.05), -1.0));
}
