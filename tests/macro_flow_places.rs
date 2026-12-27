//! Where the jumps of IF, GOTO and WHILE may go, and what the report says of the lines that a run
//! does not come to (#202), on FANUC and Haas.
//! Provenance: our own hand-written programs; the control facts are named in `src/flow_index.rs`.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, interpret_up_to};
use gcode_sim::issue::Severity;

const HEAD: &str = "O1\nG21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const TWO: [&str; 2] = ["fanuc", "haas"];

fn go(control: &str, body: &str) -> Outcome {
    run(control, &format!("{HEAD}{body}"), None)
}

fn found(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize, &str)> {
    let all = o.report.issues.iter().filter(|i| i.severity == severity);
    all.map(|i| (i.rule, i.line, i.text.as_str())).collect()
}

fn refused(control: &str, body: &str, why: &str) {
    let o = go(control, body);
    let errors = found(&o, Severity::Error);
    let named = errors.iter().any(|e| e.0 == "macro" && e.2.contains(why));
    assert!(named && !o.report.pass, "{control}: {errors:?}\n{body}");
}

/// The X of each move after the ones of the head.
fn path(o: &Outcome) -> Vec<f64> {
    let moves = o.program.moves.iter().filter(|m| m.line > 5);
    moves.map(|m| m.to[0]).collect()
}

#[test]
fn a_jump_does_not_go_into_a_program_whose_start_is_not_read() {
    let cut = "N50 G1 X10. Z-2. F100.\nG0 Z5.\nM30\n";
    for control in TWO {
        for start in [
            "O2 IF [1 EQ 1] GOTO 50",
            "O2 (DRILL) IF [1 EQ 1] GOTO 50",
            "O2 GOTO 50",
            "O2.",
            "O#2",
            ":2",
            "<SUBNAME>",
            "N1 O2",
            "/N1 O2 GOTO 50",
        ] {
            let body = format!("GOTO 50\nM30\n{start}\n{cut}");
            refused(control, &body, "may start another program");
        }
        refused(control, &format!("GOTO 50\nM30\nO2\n{cut}"), "no block N50");
    }
}

#[test]
fn a_loop_that_is_not_read_refuses_the_jumps() {
    for control in TWO {
        for (start, end) in [
            ("(A) DO1", "(A) END1"),
            ("/DO1", "/END1"),
            ("N5 /DO1", "N6 /END1"),
            ("(A) WHILE [1 EQ 1] DO1", "END1"),
            ("G0 X5. DO1", "END1 M8"),
        ] {
            let body = format!(
                "GOTO 10\n{start}\nG0 X1.\nN10 G1 X2. Z-1. F100.\nGOTO 20\n{end}\nN20 G0 Z5.\nM30\n"
            );
            refused(control, &body, "a DO or an END that is not read");
        }
        // A comment is no statement.
        let o = go(control, "GOTO 10\nG0 X1. (DO THE END)\nN10 G0 X2.\nM30\n");
        assert_eq!((found(&o, Severity::Error), path(&o)), (vec![], vec![2.0]));
        assert!(o.report.issues.iter().any(|i| i.rule == "macro-path"));
    }
}

#[test]
fn lines_after_the_end_that_a_jump_runs_are_in_the_part() {
    let macros = "#1=2\nM98 P2\nG0 Z5.\nM30\nO2\nIF [#1 EQ 2] GOTO 20\nG0 X1.\nM99\nN20 G0 X2.\n\
                  G0 X3.\nM99\n";
    let back = "GOTO 100\nN50 G0 X1.\nM30\nN100 G0 X2.\nGOTO 50\n";
    for control in TWO {
        for (body, x) in [
            (macros.replace("#1", "#101"), vec![2.0, 3.0, 3.0]),
            (back.into(), vec![2.0, 1.0]),
        ] {
            let o = go(control, &body);
            assert_eq!(
                (found(&o, Severity::Error), path(&o)),
                (vec![], x),
                "{body}"
            );
            let warned = found(&o, Severity::Warning);
            assert!(!warned.iter().any(|w| w.0 == "after-end"), "{warned:?}");
        }
    }
}

#[test]
fn a_branch_after_the_end_that_is_not_reached_is_a_warning() {
    let body = "#1=1\nIF [#1 EQ 2] GOTO 100\nG0 X1.\nM30\nN100 G0 X2.\nG0 X3.\nM30\n";
    for control in TWO {
        let o = go(control, body);
        assert_eq!((found(&o, Severity::Error), path(&o)), (vec![], vec![1.0]));
        let after = found(&o, Severity::Warning);
        let after: Vec<_> = after.iter().filter(|w| w.0 == "after-end").collect();
        assert!(after.len() == 1 && after[0].1 == 10, "{control}: {after:?}");
        // Text that no jump names is still an error, before the branch and after its end.
        for (body, line) in [
            (body.replace("M30\nN100", "M30\nG0 X9.\nN100"), 10),
            (format!("{body}G0 X9.\n"), 13),
        ] {
            let o = go(control, &body);
            let errors = found(&o, Severity::Error);
            assert!(
                errors.iter().any(|e| e.0 == "after-end" && e.1 == line),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn a_loop_of_many_short_lines_stops() {
    for control in TWO {
        let d = Dialect::by_name(control).unwrap();
        for body in ["DO1\n{}END1\nM30\n", "M98 P9990002\nM30\nO2\n{}M99\n"] {
            let text = format!("{HEAD}{}", body.replace("{}", &"\n".repeat(1000)));
            if control == "haas" && body.starts_with('M') {
                continue;
            }
            let p = interpret_up_to(&text, &d, &Options::default(), 500);
            let errors: Vec<_> = p
                .issues
                .iter()
                .filter(|i| i.severity == Severity::Error)
                .collect();
            assert!(
                errors.len() == 1 && errors[0].text.contains("more than 4000 lines"),
                "{control}: {errors:?}"
            );
        }
    }
}
