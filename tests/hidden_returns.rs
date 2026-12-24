//! A `/` before a return, when the next return does more than return (#116). Our own short programs.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG1 Z1. F300.\n";

/// The lines with a `block-skip` error.
fn hidden(o: &Outcome) -> Vec<usize> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error && i.rule == "block-skip")
        .map(|i| i.line)
        .collect()
}

/// With the switch on, the next return comes with a move, with the spindle off, or not at all.
#[test]
fn a_return_that_does_more_than_return_is_not_the_same_end() {
    for control in ["linuxcnc", "tormach", "fanuc", "haas"] {
        let sub = |end: &str| format!("{HEAD}M98 P9\nG1 Z-2.\nM30\nO9\n{end}");
        for end in [
            "/M99\nG1 Z-3. M99\n",
            "/M99\nM5\nM99\n",
            "/M99\nM5 M99\n",
            "/M99\nM30\n",
        ] {
            let o = run(control, &sub(end), None);
            assert_eq!(hidden(&o), [10], "{control}: {end:?}");
            assert!(!o.report.pass, "{control}: {end:?}");
        }
        for end in ["/M99\nN5 M99\n", "/M99\nM9\n(A)\nM99\n"] {
            let o = run(control, &sub(end), None);
            assert!(o.report.pass, "{control}: {end:?} {:?}", o.report.issues);
        }
    }
    let sub = |end: &str| format!("o9 sub\nG1 Z0.\n{end}o9 endsub\n{HEAD}o9 call\nG1 Z-2.\nM2\n");
    for control in ["linuxcnc", "tormach"] {
        let o = run(control, &sub("/o9 return\nM5\n"), None);
        assert_eq!(hidden(&o), [3], "{control}");
        let o = run(control, &sub("/o9 return\nM9\n"), None);
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
    }
}

/// The end of the main program is as before: the spindle off changes nothing there.
#[test]
fn a_spindle_off_before_the_next_end_of_the_program_is_no_error() {
    for end in ["/M30\nM5\nM30\n", "/M30\nM5 M9\nM30\n", "/M30\nM5 M30\n"] {
        let o = run("fanuc", &format!("{HEAD}{end}"), None);
        assert!(o.report.pass, "{end:?}: {:?}", o.report.issues);
    }
}

/// The blocks below a `/M99` are read once, not at each repeat.
#[test]
fn the_blocks_below_a_slash_are_read_once() {
    let comments = "(A)\n".repeat(20_000);
    let text = format!("{HEAD}M98 P9 L9999\nM30\nO9\n/M99\n{comments}M99\n");
    let start = std::time::Instant::now();
    let o = run("fanuc", &text, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    // Read at each repeat, they are 200 million lines: minutes.
    assert!(start.elapsed().as_secs() < 30);
}
