//! Subprograms below the end of the program that no call runs, or that start or end in an unusual
//! way (#111), and a `/` in the definition of a subprogram (#116). Our own short programs.

mod common;

use common::run;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG1 Z1. F300.\n";

/// The lines of the errors and of the warnings with the rule. No other rule has an error.
fn found(control: &str, text: &str, rule: &str) -> (Vec<usize>, Vec<usize>) {
    let o = run(control, text, None);
    let of = |s: Severity| {
        let all = o.report.issues.iter().filter(|i| i.severity == s);
        all.filter(|i| i.rule == rule || s == Severity::Error)
            .map(|i| {
                assert_eq!(i.rule, rule, "{control}: {}\n{text}", i.text);
                i.line
            })
            .collect::<Vec<_>>()
    };
    let (errors, warnings) = (of(Severity::Error), of(Severity::Warning));
    assert_eq!(o.report.pass, errors.is_empty(), "{control}\n{text}");
    (errors, warnings)
}

/// The text below the M30 is on line 7 and on.
fn below(control: &str, call: &str, text: &str, errors: &[usize], warnings: &[usize]) {
    let program = format!("{HEAD}{call}M30\n{text}");
    let at = |lines: &[usize]| lines.iter().map(|l| l + call.lines().count()).collect();
    let want: (Vec<usize>, Vec<usize>) = (at(errors), at(warnings));
    assert_eq!(
        found(control, &program, "after-end"),
        want,
        "{control}\n{program}"
    );
}

#[test]
fn a_haas_part_may_start_with_a_coolant_or_spindle_stop() {
    let part = "N100 M9\nG1 X3.\nM99\n";
    below("haas", "M97 P100\n", part, &[], &[]);
    below("haas", "", part, &[], &[7]);
    // More ends below the end are no part, and a second program is still an error.
    below("haas", "", "N90 M9\nN95 M30\n", &[], &[]);
    below(
        "haas",
        "",
        "N10 M5\nN20 T1 M6\nN30 G1 X5.\nN40 M30\n",
        &[7],
        &[],
    );
}

#[test]
fn a_spare_haas_part_may_run_on_into_the_part_that_is_called() {
    let parts = "N100 G1 X5.\nN200 G1 Z0.\nM99\n";
    below("haas", "M97 P200\n", parts, &[], &[7]);
}

#[test]
fn a_spare_subprogram_may_have_more_than_one_return() {
    for control in ["fanuc", "haas"] {
        let two = "O9\nG1 X5.\nM99\nG1 X6.\nM99\n";
        below(control, "", two, &[], &[7]);
        // Below the last return there is no return left.
        below(control, "", &format!("{two}G1 X7.\n"), &[12], &[7]);
        below(control, "", &format!("{two}G1 X7.\n%\n"), &[12], &[7]);
        below(control, "", &format!("{two}G1 X7.\nM30\n"), &[12], &[7]);
        // Below the plain M99 of a subprogram that was run, a move is lost.
        below(control, "M98 P9\n", two, &[10], &[]);
    }
    for control in ["linuxcnc", "tormach"] {
        let sub = "o9 sub\no10 if [#1 EQ 0]\no9 return\no10 endif\nG1 X5.\no9 endsub\n";
        below(control, "", sub, &[], &[7]);
        // A return is not the end of the definition.
        below(control, "", "o9 sub\no9 return\nG1 X5.\n", &[7], &[]);
    }
}

#[test]
fn a_return_or_endsub_of_no_subprogram_is_program_text() {
    for control in ["linuxcnc", "tormach"] {
        below(control, "", "o9 return\n", &[7], &[]);
        below(control, "", "o9 endsub\n", &[7], &[]);
        below(control, "", "o9 sub\nM99\no9 endsub\n", &[], &[7]);
    }
}

/// With the switch on, the definition has another start or end than the one that was read.
#[test]
fn a_slash_at_the_start_or_end_of_a_definition_is_an_error() {
    let check = |control: &str, sub: &str, errors: &[usize], warnings: &[usize]| {
        let text = format!("{sub}{HEAD}M30\n");
        let want = (errors.to_vec(), warnings.to_vec());
        assert_eq!(found(control, &text, "block-skip"), want, "{control} {sub}");
    };
    for (control, start, end) in [
        ("linuxcnc", "o9 sub", "o9 endsub"),
        ("tormach", "o9 sub", "o9 endsub"),
        ("centroid", "O9100", "M99"),
    ] {
        check(control, &format!("{start}\nG1 X3.\n{end}\n"), &[], &[]);
        check(control, &format!("{start}\nG1 X3.\n/{end}\n"), &[3], &[3]);
        check(control, &format!("/{start}\nG1 X3.\n{end}\n"), &[1], &[1]);
        // The switch skips all of it, and its call.
        let all = format!("/{start}\n/G1 X3.\n(A)\n/{end}\n");
        check(control, &all, &[], &[1]);
        let call = if control == "centroid" {
            "/M98 P9100"
        } else {
            "/o9 call"
        };
        let text = format!("{all}{HEAD}{call}\nM30\n");
        assert_eq!(
            found(control, &text, "block-skip"),
            (vec![], vec![1]),
            "{control}"
        );
    }
}
