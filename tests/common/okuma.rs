//! Helpers for the Okuma OSP tests (#8): the start of a program, and its errors.

use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

use super::run;

/// The start of a program: T1 (6 mm flat) over X0 Y0 at Z5, spindle on.
pub const HEAD: &str =
    "O1000\nG21 G90 G17 G40 G80\nT1 M6\nG15 H1\nS5000 M3\nG0 X0. Y0.\nG56 Z5. H1\n";
/// The lines of HEAD.
pub const HEAD_LINES: usize = 7;

pub fn after_head(body: &str) -> Outcome {
    run("okuma", &format!("{HEAD}{body}M2\n"), None)
}

pub fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let bad = |i: &&gcode_sim::issue::Issue| i.severity == Severity::Error;
    let list = o.report.issues.iter().filter(bad);
    list.map(|i| (i.rule, i.line)).collect()
}

/// `body` gives exactly one error, `rule`, on its first line.
pub fn refused(body: &str, rule: &str) {
    let o = after_head(body);
    assert_eq!(
        errors(&o),
        [(rule, HEAD_LINES + 1)],
        "{body}: {:?}",
        o.report.issues
    );
    assert!(!o.report.pass, "{body}");
}
