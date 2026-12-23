//! A cutting program with Windows line ends reads the same as with LF, and a carriage return in the
//! middle of a line is refused (#131). Provenance: our own code.

mod common;

use common::{config, hole, outline, program};
use nc2sc_sheet::run;

#[test]
fn a_program_reads_the_same_with_other_line_ends() {
    // A block that starts with / has its own warning.
    let text = program(&[hole(), outline()]).replacen("G16\n", "/G16\n", 1);
    assert!(text.contains("/G16"));
    let report = |t: &str| {
        let o = run(t, "test.nc", &config()).unwrap();
        serde_json::to_string(&o.report).unwrap()
    };
    for end in ["\r\n", "\n\r\r"] {
        assert_eq!(report(&text), report(&text.replace('\n', end)), "{end:?}");
    }
}

#[test]
fn a_carriage_return_inside_a_line_is_refused() {
    // Without the refusal the cut is a part of the comment, and is lost.
    let text = program(&[hole(), outline()]);
    let lost = text.replacen("G16\n", "G16 ;on\r", 1);
    assert_ne!(lost, text);
    let e = run(&lost, "test.nc", &config()).err().unwrap();
    assert!(e.contains("carriage return"), "{e}");
}
