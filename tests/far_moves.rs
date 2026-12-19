//! Very large coordinates: the run ends, a number out of range is an error, and a long move over
//! the stock cuts the same as a short one (#35).

mod common;

use common::{h, rules, run};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-1 F300\n";

fn errors(line: &str) -> Vec<(&'static str, usize)> {
    let o = run("linuxcnc", &format!("{HEAD}{line}\nM30\n"), None);
    assert!(!o.report.pass, "{line}");
    let mut r = rules(&o);
    r.retain(|(rule, _)| *rule == "out-of-range" || *rule == "arc");
    r
}

#[test]
fn a_coordinate_out_of_range_is_an_error_and_the_run_ends() {
    let nines = "9".repeat(309);
    for number in ["10000000000000000", "1000001", "-1000001", &nines] {
        for axis in ["X", "Y", "Z"] {
            let line = format!("G1 {axis}{number}");
            assert_eq!(errors(&line), [("out-of-range", 6)], "{line}");
        }
    }
    // Incremental moves add up, and so do arcs and cycles.
    assert_eq!(errors("G91 G1 X600000\nG1 X600000"), [("out-of-range", 7)]);
    assert_eq!(errors("G2 I10000000 J0"), [("arc", 6)]);
    assert_eq!(errors(&format!("G2 I{nines} J0")), [("arc", 6)]);
    let cycle = errors("G81 X2000000 Y0 Z-1 R1 F100");
    assert!(cycle.contains(&("out-of-range", 6)), "{cycle:?}");
}

#[test]
fn a_long_move_cuts_the_stock_like_a_short_one() {
    let far = run(
        "linuxcnc",
        &format!("{HEAD}G1 X900000\nG1 X-900000\n"),
        None,
    );
    let near = run("linuxcnc", &format!("{HEAD}G1 X100\nG1 X-100\n"), None);
    assert!(far.report.pass && near.report.pass);
    assert_eq!(h(&far.dexel, 19.0, 0.0), -1.0);
    let off = far
        .dexel
        .h
        .iter()
        .zip(&near.dexel.h)
        .filter(|(a, b)| (*a - *b).abs() > 1e-6)
        .count();
    assert_eq!(off, 0);
    // A move beside the stock cuts nothing.
    let beside = "G21 G90\nT1 M6\nS5000 M3\nG0 X-900000 Y24\nG1 Z-1 F300\nG1 X900000\n";
    let o = run("linuxcnc", beside, None);
    assert_eq!(o.report.run.removed_mm3, 0.0);
}
