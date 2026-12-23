//! The grblHAL blocks that do not run (#3): two codes of one modal group, a word that is missing, and
//! a cycle word in a block that drills nothing; and G1 after G80. Provenance: our own programs, with
//! results known by hand; the rules are those of `data/ncfacts/grblhal.jsonl`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

/// T1 is a 6 mm flat end mill, over X0 Y0. The head has 4 lines.
const HEAD: &str = "G21 G90 G17\nT1 M6\nM3 S1000\nG0 X0 Y0 Z5\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

#[test]
fn two_codes_of_one_modal_group_or_a_word_twice_stop_the_block() {
    // The groups are those of p.2; M48 with M49 is group 9 of RS274NGC v3.
    for line in [
        "G0 G1 Z-1 F100",
        "G1 G1 Z-1 F100",
        "G80 G1 Z-1 F100",
        "G81 G83 Z-2 R1 Q1 F100",
        "G53 G0 G2 X5 I2.5 F100",
        "G4 G53 G0 Z-1 P1",
        "G17 G18",
        "G90 G91",
        "G90.1 G91.1",
        "G93 G94",
        "G20 G21",
        "G40 G41 D1",
        "G43.1 G49 Z0",
        "G98 G99",
        "G50 G51 X2",
        "G54 G55",
        "M0 M1",
        "M62 M63 P1",
        "M3 M5",
        "M7 M8",
        "M48 M49",
        // One word of each letter, also from RS274NGC v3.
        "G1 Z0 Z-1 F100",
    ] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("block-refused", 5)], "{line}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{line}");
    }
    // Nothing of the block runs, not even its unit.
    let p = format!("{HEAD}G20 G0 G1\nG1 Z-0.1 F100\nM30\n");
    let o = run("grblhal", &p, None);
    assert_eq!(errors(&o), [("block-refused", 5)]);
    assert!((h(&o.dexel, 0.05, 0.05) + 0.1).abs() < 1e-6);
    // One code of each group is a good block.
    let all = "G17 G21 G90 G91.1 G94 G40 G49 G50 G54 G61 G98 G1 Z-1 F100 M3 M8";
    let o = run("grblhal", &format!("{HEAD}{all}\nM30\n"), None);
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
}

#[test]
fn g80_goes_back_to_g1() {
    let p = format!("{HEAD}G81 Z-1 R1 F100\nG80\nZ-2\nM30\n");
    let o = run("grblhal", &p, None);
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert_eq!(h(&o.dexel, 0.05, 0.05), -2.0);
    // No fact says what axis words in the block of the G80 do, unless another code takes them.
    let p = format!("{HEAD}G81 Z-1 R1 F100\nG80 X10\nM30\n");
    assert_eq!(errors(&run("grblhal", &p, None)), [("not-simulated", 6)]);
    let p = format!("{HEAD}G81 Z-1 R1 F100\nG80 G28 G91 Z0\nM30\n");
    assert_eq!(errors(&run("grblhal", &p, None)), []);
}

#[test]
fn a_cycle_word_in_a_block_that_drills_nothing_is_an_error() {
    // The document is not sure of L (p.12), and does not say if such a block keeps the words.
    let first = "G83 Z-1 R1 Q1 F100";
    for line in [
        "G83 L2",
        "L2",
        "G83 L0",
        "G83 Q0",
        "G83 R3",
        "R3",
        "G43.1 Z0 L2",
        "P-1",
        "P2",
        "M66 P1 L3 Q2 R3",
    ] {
        let o = run("grblhal", &format!("{HEAD}{first}\n{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("cycle", 6)], "{line}");
    }
    let o = run("grblhal", &format!("{HEAD}G81 L2\nM30\n"), None);
    assert_eq!(errors(&o), [("cycle", 5)]);
    // L1 is one hole, and the words of another code are not the cycle's.
    for line in ["G83 L1", "G83", "X5 L1", "G4 P1", "M62 P1", "M66 P1 L3 Q2"] {
        let o = run("grblhal", &format!("{HEAD}{first}\n{line}\nM30\n"), None);
        assert_eq!(errors(&o), [], "{line}: {:?}", o.report.issues);
    }
}

#[test]
fn a_dwell_below_zero_alone_in_a_block_of_a_cycle_is_an_error() {
    let p = format!("{HEAD}G82 Z-1 R1 P1 F100\nP-1\nX5\nM30\n");
    assert_eq!(errors(&run("grblhal", &p, None)), [("cycle", 6)]);
}

#[test]
fn a_cycle_whose_axis_words_are_those_of_another_code_is_an_error() {
    // The Z is an offset (p.10) or a point on the way home (p.8), so the cycle has no depth (p.12).
    for line in [
        "G83 G43.1 Z0 F100",
        "G83 G43.1 Z0 R1 Q1 F100",
        "G81 G43.1 Z0 R1 F100",
        "G83 G28 Z0 F100",
        "G30 G81 Z0 R1 F100",
    ] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("cycle", 5)], "{line}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{line}");
    }
    // Also when the cycle is in force already.
    for line in ["G81 G43.1 Z0", "G81 G28 Z0", "G81 G28"] {
        let p = format!("{HEAD}G81 Z-1 R1 F100\n{line}\nM30\n");
        assert_eq!(errors(&run("grblhal", &p, None)), [("cycle", 6)], "{line}");
    }
}

#[test]
fn text_with_no_address_letter_is_an_error_also_alone_in_its_block() {
    for (control, head) in [
        ("grblhal", HEAD),
        ("grbl", "G21 G90 G17\nT1\nM3 S1000\nG0 X0 Y0 Z5\n"),
    ] {
        for line in ["123", "-1.5", "123 (T1)", "/ 5"] {
            let o = run(control, &format!("{head}{line}\nG0 X5\nM30\n"), None);
            assert_eq!(errors(&o), [("word-format", 5)], "{control}: {line}");
        }
        for line in ["", "%", "(123)", "; 123", "/"] {
            let o = run(control, &format!("{head}{line}\nG0 X5\nM30\n"), None);
            assert_eq!(errors(&o), [], "{control}: {line}");
        }
    }
}

#[test]
fn a_code_without_a_word_that_it_needs_is_an_error() {
    for line in [
        "G4",
        "M56",
        "M62",
        "M63",
        "M64",
        "M65",
        "M66",
        "M66 L0",
        "M66 P1 L3",
        "M66 E1 L3 Q1",
        "M67",
        "M67 E1",
        "M67 Q1",
        "M68 E1",
        "M68 Q1",
        // A value that the word cannot have: P of M56 (p.19), L of M66 (p.20), a time and a pin.
        "M56 P2",
        "M56 P0.5",
        "M56 P-1",
        "M66 P1 L5 Q1",
        "M66 P1 L-1",
        "M66 P1 L1.5 Q1",
        "G4 P-1",
        "M62 P-1",
        "M65 P0.5",
        "M66 P-1",
        "M66 E-1",
        "M67 E-1 Q1",
        "M68 E0.5 Q1",
        "G1 Z-1",
        "G2 X5 I2.5",
    ] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("block-refused", 5)], "{line}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{line}");
    }
    for line in [
        "G4 P0",
        "M56 P0",
        "M56 P1",
        "M65 P0",
        "M66 P1",
        "M66 E1 L0",
        "M66 P1 L3 Q1",
        "M66 P1 L4 Q1",
        "M67 E1 Q10",
        "M68 E0 Q0",
        "G1",
        "F100\nG1 Z-1",
        "G93 G1 Z-1 F2",
    ] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [], "{line}: {:?}", o.report.issues);
    }
    // In G93 each feed move needs its own F.
    let p = format!("{HEAD}G93 G1 Z-1 F2\nX5\nM30\n");
    assert_eq!(errors(&run("grblhal", &p, None)), [("block-refused", 6)]);
}

#[test]
fn r_or_p_of_an_arc_with_no_end_and_no_centre_is_an_error() {
    // There is no arc to cut, so without the error the block would be dropped without a word.
    for (block, line) in [
        ("G2 R5. P2 F100", 5),
        ("G2 R5. F100", 5),
        ("G3 R5. F100", 5),
        ("G2 P2 F100", 5),
        ("G2 X10. R5. F100\nR5.", 6),
        ("G2 X10. R5. F100\nP2", 6),
        ("G2 X10. R5. F100\nM66 P1 L3 Q2 R5.", 6),
    ] {
        let o = run("grblhal", &format!("{HEAD}{block}\nM30\n"), None);
        assert_eq!(errors(&o), [("block-refused", line)], "{block}");
        assert!(!o.report.pass, "{block}");
    }
    // A bare mode, a full circle, and a P of another code.
    for block in [
        "G2\nX10 R5 F100",
        "G2 F200",
        "G2 I5 F100",
        "G2 X10 R5 F100\nG4 P1",
        "G2 X10 R5 F100\nM62 P1",
        "G2 X10 R5 F100\nM66 P1 L3 Q2",
        "G2 X10 R5 F100\nM56 P1",
    ] {
        let o = run("grblhal", &format!("{HEAD}{block}\nM30\n"), None);
        assert_eq!(errors(&o), [], "{block}: {:?}", o.report.issues);
    }
}
