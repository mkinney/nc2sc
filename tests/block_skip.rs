//! Blocks that start with `/` (#116): run, with one warning for each program, and an error where the
//! `/` can skip an end above other blocks. Our own short programs.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG1 Z1. F300.\n";

fn found(o: &Outcome, severity: Severity) -> Vec<usize> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == severity && i.rule == "block-skip")
        .map(|i| i.line)
        .collect()
}

fn check(control: &str, text: &str, error: &[usize], warning: &[usize]) -> Outcome {
    let o = run(control, text, None);
    let issues = &o.report.issues;
    assert_eq!(
        found(&o, Severity::Error),
        error,
        "{control}: {issues:?}\n{text}"
    );
    assert_eq!(
        found(&o, Severity::Warning),
        warning,
        "{control}: {issues:?}\n{text}"
    );
    o
}

#[test]
fn a_slash_block_is_run_with_one_warning() {
    for control in [
        "linuxcnc", "tormach", "fanuc", "haas", "centroid", "grbl", "grblhal", "mach3", "mach4",
        "mazak",
    ] {
        let head = if control == "grbl" {
            HEAD.replace(" M6", "")
        } else {
            HEAD.to_string()
        };
        let o = check(
            control,
            &format!("{head}G0 X1.\n/G1 Z-1.\n/G1 X5.\nM30\n"),
            &[],
            &[7],
        );
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        assert_eq!(h(&o.dexel, 1.05, 0.05), -1.0, "{control}");
        // A / with only a comment, and a / in a comment.
        check(
            control,
            &format!("{head}/(A)\nG1 Z0. (3/4)\nM30\n"),
            &[],
            &[],
        );
        // Two slashes are a comment on Mach3.
        if control == "mach3" {
            check(control, &format!("{head}//G1 Z-1.\nM30\n"), &[], &[]);
        }
    }
}

#[test]
fn okuma_and_sinumerik_have_the_same_rule() {
    check(
        "okuma",
        "G15 H1\nG56 H1\nG0 X0.\n/G0 X5.\n/G0 X6.\nM30\n",
        &[],
        &[4],
    );
    // A sequence name before the slash, or a switch number after it (#114), is a slash too: before an
    // end, in the blocks after it, and in the text after the end.
    let end = |end: &str| format!("G15 H1\nG56 H1\nG0 X0.\n{end}");
    for slash in ["/", "N1 /", "/2 "] {
        check(
            "okuma",
            &end(&format!("{slash}M02\nG0 X9.\nM02\n")),
            &[4],
            &[4],
        );
        check(
            "okuma",
            &end(&format!("/M02\n{slash}G0 X9.\nM02\n")),
            &[],
            &[4],
        );
        let o = check("okuma", &end(&format!("M02\n{slash}M02\n")), &[], &[]);
        let after = |i: &gcode_sim::issue::Issue| i.rule == "after-end";
        assert!(!o.report.issues.iter().any(after), "{slash}");
    }
    let text = "G17 G71 G90\nG0 X0 Y0 Z5\n/G0 X5\n/G0 X6\nM30\n";
    check("sinumerik", text, &[], &[3]);
    check("sinumerik", "G17 G71 G90\nG0 X0 Y0 Z5\nM30\n", &[], &[]);
}

#[test]
fn a_slash_before_an_end_above_other_blocks_is_an_error() {
    for control in ["linuxcnc", "tormach", "fanuc", "haas", "centroid", "mazak"] {
        for end in ["/M30\nG1 Z-3.\nM30\n", "/M2\n(A)\nM5\nG1 Z-3.\nM30\n"] {
            let o = check(control, &format!("{HEAD}{end}"), &[6], &[6]);
            assert!(!o.report.pass, "{control}");
        }
        // Without the /M30 there is another end, or the end of the file.
        for end in [
            "/M30\nM30\n",
            "/M30\n/M30\nM5\nM30\n%\n",
            "/M30\n%\n",
            "/M30\n",
        ] {
            let o = check(control, &format!("{HEAD}{end}"), &[], &[6]);
            assert!(o.report.pass, "{control}: {end:?} {:?}", o.report.issues);
        }
    }
    // The subprogram below would be run once more.
    let text = format!("{HEAD}M98 P9\n/M30\nO9\nG1 Z0.\nM99\n");
    check("fanuc", &text, &[7], &[7]);
}

#[test]
fn a_slash_before_a_return_is_an_error_unless_a_return_follows() {
    for control in ["linuxcnc", "tormach", "fanuc", "haas"] {
        let sub = |end: &str| format!("{HEAD}M98 P9 L2\nM30\nO9\nG1 Z0.\n{end}");
        check(control, &sub("/M99\nG1 Z-3. F300.\nM99\n"), &[10], &[10]);
        check(control, &sub("/M99\nM99\n"), &[], &[10]);
        // No return is left.
        check(control, &sub("/M99\n"), &[10], &[10]);
        // The call itself: the warning is enough.
        let text = format!("{HEAD}/M98 P9\nM30\nO9\nG1 Z0.\nM99\n");
        check(control, &text, &[], &[6]);
    }
    let sub = |end: &str| format!("o9 sub\nG1 Z0.\n{end}o9 endsub\n{HEAD}o9 call\nM2\n");
    for control in ["linuxcnc", "tormach"] {
        check(control, &sub("/o9 return\nG1 Z-3.\n"), &[3], &[3]);
        check(control, &sub("/o9 return\n"), &[], &[3]);
        let call = sub("").replace("o9 call", "/o9 call");
        check(control, &call, &[], &[9]);
    }
}
