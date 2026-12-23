//! Tests of `motion.rs`: the cap on the moves of a run. Provenance: our own programs.

use crate::dialect::Dialect;
use crate::interp::{Options, interpret, interpret_up_to};
use crate::issue::Severity;

#[test]
fn too_many_moves_is_one_error_and_ends_the_run() {
    let d = Dialect::by_name("linuxcnc").unwrap();
    let o = Options {
        chord_mm: 0.002,
        ..Options::default()
    };
    let text = "G21 G90 G17\nG0 X10 Y0 Z5\nG2 I-10 J0 F100\nG2 I-10 J0\nG1 X0\nM30\n";
    let whole = interpret(text, &d, &o);
    assert!(whole.issues.iter().all(|i| i.severity != Severity::Error));
    let n = whole.moves.len();
    assert_eq!(interpret_up_to(text, &d, &o, n).issues, whole.issues);
    // One less than the program needs: the last move is missing, and the run says so.
    for (max, line) in [(n - 1, 5), (10, 3)] {
        let cut = interpret_up_to(text, &d, &o, max);
        assert_eq!(cut.moves.len(), max);
        let found = cut.issues.iter().filter(|i| i.rule == "too-many-moves");
        let found: Vec<_> = found.map(|i| (i.severity, i.line)).collect();
        assert_eq!(found, [(Severity::Error, line)]);
    }
}
