//! #138: a cycle code with no X, Y, Z or R on Mach3 and Mach4 is an error, not a block that drills
//! nothing in silence. Provenance: our own programs; the rule of Mach3 is on p.10-26 of Using
//! Mach3Mill (Release 1.84), and the Mach4 Mill Programming Guide (Version 1.1) has none.

mod common;

use common::run;
use gcode_sim::issue::Severity;

const BOTH: [&str; 2] = ["mach3", "mach4"];
/// T4 is a 5 mm drill. The first line after it is line 6.
const HEAD: &str = "G21 G90 G17 G94\nT4 M6\nM3 S1000\nG0 X0 Y0 Z5\nG98 G81 X0 Y0 Z-4 R1 F100\n";

/// The errors of [`HEAD`] with these lines after it, and the number of moves.
fn after_a_hole(control: &str, lines: &str) -> (Vec<(&'static str, usize)>, usize) {
    let o = run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None);
    let errors = o.report.issues.iter();
    let errors = errors.filter(|i| i.severity == Severity::Error);
    (
        errors.map(|i| (i.rule, i.line)).collect(),
        o.report.run.moves,
    )
}

#[test]
fn a_cycle_code_with_no_axis_word_is_an_error() {
    for control in BOTH {
        let moves = after_a_hole(control, "").1;
        for line in [
            "G81",
            "G81 F200",
            "G81 L2",
            "G82 P1",
            "G83 Q1",
            "G84",
            "G99 G81",
            "G50.1 G81",
        ] {
            let found = after_a_hole(control, line);
            assert_eq!(
                found,
                (vec![("cycle-no-axis", 6)], moves),
                "{control} {line}"
            );
        }
    }
    for line in ["G74", "G84.2", "G84.3"] {
        let found = after_a_hole("mach4", line).0;
        assert_eq!(found, [("cycle-no-axis", 6)], "{line}");
    }
}

#[test]
fn a_cycle_code_beside_a_dwell_is_an_error() {
    let mach3 = after_a_hole("mach3", "G4 P1 G81").0;
    assert_eq!(mach3, [("cycle-no-axis", 6)]);
    // Mach4 allows no other code beside G4, and that is said once.
    for line in ["G4 P1 G81", "G4 X500 G81"] {
        let mach4 = after_a_hole("mach4", line).0;
        assert_eq!(mach4, [("not-simulated", 6)], "{line}");
    }
}

#[test]
fn a_block_that_has_its_own_error_gets_no_second_one() {
    for control in BOTH {
        // An R alone (#4), and a cycle beside a machine position.
        assert_eq!(after_a_hole(control, "G81 R2").0, [("cycle", 6)]);
        assert_eq!(after_a_hole(control, "G28 G81").0, [("not-simulated", 6)]);
    }
}

#[test]
fn the_text_names_the_source_of_the_rule() {
    for (control, part) in [("mach3", "p.10-26"), ("mach4", "no rule")] {
        let o = run(control, &format!("{HEAD}G81\nG80\nM30\n"), None);
        let mut all = o.report.issues.iter();
        let text = &all.find(|i| i.rule == "cycle-no-axis").unwrap().text;
        assert!(text.contains(part), "{control}: {text}");
    }
}

#[test]
fn ordinary_blocks_of_a_cycle_give_no_error() {
    for control in BOTH {
        for lines in [
            "X5",
            "G81 X5",
            "G81 Y5",
            "G81 Z-5",
            "G82 X5 Y5 Z-3 R1 P1",
            "F200\nX5",
            "M8\nX5",
            "G4 P1\nX5",
            "G99\nX5",
            "G80\nG0 X5",
            "G0\nX5",
        ] {
            assert_eq!(after_a_hole(control, lines).0, [], "{control} {lines}");
        }
    }
}
