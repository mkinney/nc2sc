//! M212 and M213 on the plasma control: they can pause the program like an M1 (#27).
//! Provenance: our own programs; the pause is in Tormach UM10770 p.148 (`data/ncfacts`).

mod common;

use common::*;
use nc2sc_sheet::Report;

const NONE: [&str; 0] = [];
const CODES: [&str; 4] = ["M212 P1", "M213 P70", "M213", "M1"];

/// A square with a lead-in: `off` stands before the torch goes on and after it is off, `on` is in
/// the middle of the cut.
fn square(off: &str, on: &str) -> Report {
    let path = format!("G1 X10. Y10. F2000.\nY40.\n{on}X40.\nY10.\nX10.\nG40\nG1 X5.");
    let one = cut("X5. Y5.", &format!("G41.1 D1.\n{path}"));
    go(&[format!("{off}{one}{off}")]).report
}

#[test]
fn a_code_that_can_pause_with_the_torch_on_is_a_warning() {
    for m in CODES {
        let r = square("", &format!("{m}\n"));
        assert_eq!(rules(&r), ["stop-with-torch-on"], "{m}: {:?}", r.issues);
        assert!(r.pass, "{m}");
        let adapter = r.issues.iter().any(|i| i.text.contains("Hypertherm"));
        assert_eq!(adapter, m != "M1", "{m}: {:?}", r.issues);
    }
}

#[test]
fn with_the_torch_off_it_is_no_finding() {
    for m in CODES {
        let r = square(&format!("{m}\n"), "");
        assert_eq!(rules(&r), NONE, "{m}: {:?}", r.issues);
        assert!(r.pass, "{m}");
    }
}
