//! An M code of the machine's builder that changes the moves after it, and a copy of the program
//! without it (#162). Provenance: our own program, with the result known by hand; what the code does
//! is up to the builder, so gcode-sim must not guess it.

mod common;

use common::run;
use gcode_sim::issue::Severity::Error;

/// A cut to X12. `on` and `off` are the lines that a mirror image would need.
fn program(on: &str, off: &str) -> String {
    format!(
        "G21 G90 G17 G94 G40 G49 G80\nG54\nT1 M6\nS5000 M3\nG0 G43 H1 Z5. X0. Y0.\n{on}\
         G1 Z-1. F100.\nG1 X12. Y5.\nG0 Z5.\n{off}M5\nM30\n"
    )
}

/// The copy passes, though a machine with a mirror image at M21 cuts to X-12. So the error of the
/// program itself is the only thing that tells the user, and the advice in the changelog is only for
/// codes that change nothing for what comes after them.
#[test]
fn a_copy_without_a_mirror_code_passes_so_the_code_stays_an_error() {
    let copy = run("fanuc", &program("", ""), None);
    assert!(copy.report.pass, "{:?}", copy.report.issues);

    let o = run("fanuc", &program("M21\n", "M23\n"), None);
    assert!(!o.report.pass);
    let errors = o.report.issues.iter().filter(|i| i.severity == Error);
    let errors: Vec<_> = errors.map(|i| (i.rule, i.line)).collect();
    let rule = "code-not-interpreted";
    assert_eq!(errors, [(rule, 6), (rule, 10)], "{:?}", o.report.issues);
}
