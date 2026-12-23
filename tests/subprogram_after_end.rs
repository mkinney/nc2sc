//! The closing `%` ends the program: what follows it is not run, and that is an error (#9). And
//! calls while cutter compensation is on (#1). Our own short programs.

mod common;

use common::{config, h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG1 Z1. F300.\n";
/// One step down.
const DOWN: &str = "G91 G1 Z-1. F300.\nG90\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// The line of the last block of `text`.
fn last(text: &str) -> usize {
    text.lines().count()
}

#[test]
fn a_call_after_the_closing_percent_is_an_error_and_is_not_run() {
    for (control, sub, call) in [
        ("linuxcnc", format!("o9 sub\n{DOWN}o9 endsub\n"), "o9 call"),
        ("tormach", format!("o9 sub\n{DOWN}o9 endsub\n"), "o9 call"),
        ("centroid", format!("O9100\n{DOWN}M99\n"), "M98 P9100"),
    ] {
        for open in ["%\n", ""] {
            let whole = format!("{open}{sub}{HEAD}{call}\n%\n");
            let o = run(control, &whole, None);
            assert_eq!(errors(&o), [], "{control}: {:?}", o.report.issues);
            assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control}");

            // The second call would cut to Z-1.
            let more = format!("{whole}{call}\n");
            let o = run(control, &more, None);
            assert_eq!(errors(&o), [("after-end", last(&more))], "{control}");
            assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control}");
            assert!(!o.report.pass, "{control}");
        }
    }
}

#[test]
fn a_move_after_the_closing_percent_is_an_error_or_is_run() {
    for control in [
        "linuxcnc", "tormach", "fanuc", "haas", "centroid", "grbl", "grblhal", "mazak",
    ] {
        // Grbl has no M6: its T names the tool.
        let head = if control == "grbl" {
            HEAD.replace(" M6", "")
        } else {
            HEAD.to_string()
        };
        let whole = format!("%\n{head}G1 Z-1.\nG0 Z5.\n%\n");
        let o = run(control, &whole, None);
        assert_eq!(errors(&o), [], "{control}: {:?}", o.report.issues);
        // Empty lines and comments are no program text.
        let o = run(control, &format!("{whole}\n(END)\n"), None);
        assert_eq!(errors(&o), [], "{control}: {:?}", o.report.issues);

        let more = format!("{whole}\nG1 Z-3.\n");
        let o = run(control, &more, None);
        // No fact says that a `%` ends the program on these three: the move is run, not dropped.
        let (found, z) = if matches!(control, "grbl" | "grblhal" | "mazak") {
            (vec![], -3.0)
        } else {
            (vec![("after-end", last(&more))], -1.0)
        };
        assert_eq!(errors(&o), found, "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), z, "{control}");
    }
}

#[test]
fn a_tool_comment_after_the_closing_percent_still_counts() {
    // T8 is called a drill and a tap: no angle is assumed for it (#54).
    let mut cfg = config("fanuc");
    cfg.assumed.drill = Some(118.0);
    let main =
        "%\nG21 G90\n(T8 drill - DRILL D6)\nT8 M6\nM3\nG0 X0. Y0. Z5.\nG1 Z-1. F100.\nG0 Z5.\n";
    let run = |end: &str| gcode_sim::run(&format!("{main}{end}"), "t.nc", None, &cfg).unwrap();
    assert!(run("%\n").report.pass);
    for end in ["%\n(tap T8)\n", "% (tap T8)\n"] {
        let o = run(end);
        let found = o.report.issues.iter().map(|i| i.rule);
        assert!(!o.report.pass, "{end}");
        assert!(
            found.into_iter().any(|r| r == "tool-comments-disagree"),
            "{end}"
        );
    }
}

#[test]
fn a_percent_inside_a_sub_is_a_missing_endsub() {
    for control in ["linuxcnc", "tormach"] {
        let text = format!("%\n{HEAD}G1 Z-1.\no9 sub\n%\nG1 Z-4.\no9 endsub\nG1 X10.\nM30\n");
        let o = run(control, &text, None);
        assert_eq!(errors(&o), [("subprogram", 8)], "{control}");
        assert!(
            (o.report.issues.iter()).any(|i| i.text.contains("has no endsub")),
            "{control}"
        );
        // What is below the `endsub` is not run.
        assert_eq!(h(&o.dexel, 9.05, 0.05), 0.0, "{control}");
    }
}

/// A 16 mm square with the tool on its left, from beside it and back.
const LEAD_IN: &str = "G1 Z-2. F300.\nG41 D1 G1 X-8. Y-12.\n";
const SIDES: &str = "Y8.\nX8.\nY-8.\nX-12.\n";
const LEAD_OUT: &str = "G40 G1 X-16. Y-16.\n";
const START: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X-16. Y-16. Z5.\n";

#[test]
fn compensation_inside_one_subprogram_cuts_as_written_out() {
    let square = format!("{LEAD_IN}{SIDES}{LEAD_OUT}G0 Z5.\n");
    for control in ["linuxcnc", "fanuc", "haas"] {
        let called = format!("O1\n{START}M98 P9 L2\nM30\nO9\n{square}M99\n");
        let called = run(control, &called, None);
        assert_eq!(errors(&called), [], "{:?}", called.report.issues);
        let by_hand = run(control, &format!("O1\n{START}{square}{square}M30\n"), None);
        assert_eq!(errors(&by_hand), []);
        assert_eq!(called.dexel.h, by_hand.dexel.h, "{control}");
        assert_eq!(h(&called.dexel, -8.05, 0.05), -2.0, "{control}");
    }
}

#[test]
fn a_call_or_a_return_while_compensation_is_on_is_an_error() {
    for control in ["linuxcnc", "fanuc", "haas"] {
        // The call is on line 8, and the return on line 16.
        let call = format!("O1\n{START}{LEAD_IN}M98 P9\n{LEAD_OUT}M30\nO9\n{SIDES}M99\n");
        let o = run(control, &call, None);
        assert_eq!(errors(&o), [("cutter-comp", 8)], "{control}");
        let ret = format!("O1\n{START}M98 P9\n{LEAD_OUT}M30\nO9\n{LEAD_IN}{SIDES}M99\n");
        let o = run(control, &ret, None);
        assert_eq!(errors(&o), [("cutter-comp", 16)], "{control}");
    }
    let sub = format!("o9 sub\n{SIDES}o9 endsub\n{START}{LEAD_IN}o9 call\n{LEAD_OUT}M2\n");
    let o = run("linuxcnc", &sub, None);
    assert_eq!(errors(&o), [("cutter-comp", 13)]);
}
