//! The tapping lock (#54): a plain drill takes no assumed angle when a tapping cycle is in force
//! for one of its moves. One test for every code of `dialect::tapping_codes` of every control: the
//! code on the line, the cycle kept at a later position with no G word, and the cycle kept through
//! a tool change (the review of ea10f3a, finding 1). Provenance: our own programs and checks.

mod common;

use common::config;
use gcode_sim::dialect::{Dialect, one_block_tapping, tapping_codes};
use gcode_sim::tools::{self, AssumedAngles};
use gcode_sim::{Config, Outcome};

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

/// Every control but Grbl, which has no cycle and no tool change.
const CONTROLS: [&str; 10] = [
    "linuxcnc", "tormach", "fanuc", "centroid", "haas", "grblhal", "mach3", "mach4", "mazak",
    "okuma",
];

fn cfg(control: &str, table: &str) -> Config {
    Config {
        tools: tools::parse_table(table).unwrap(),
        assumed: USUAL,
        ..config(control)
    }
}

/// `G84.2` from 842.
fn code(g: i64) -> String {
    match g % 10 {
        0 => format!("G{}", g / 10),
        t => format!("G{}.{t}", g / 10),
    }
}

/// `first` makes the first hole with the tapping code `g` on the line, then a hole at a later
/// position with no G word; then `second` comes in by a tool change and makes a hole with no G
/// word. T1 is a drill with its angle given; T8 is a plain drill with none.
fn program(g: i64, first: u32, second: u32) -> String {
    let words = if g == 331 {
        "Z-5. K1."
    } else {
        "Z-5. R1. F100."
    };
    format!(
        "(T1 T1 118deg drill - DRILL D6)\n(T8 drill - DRILL D6)\nG21 G90 G17\nT{first} M6\nS500 M3\nG0 X0. Y0. Z5.\n{} X0. Y0. {words}\nX5. Y0.\nT{second} M6\nX10. Y0.\nG80\nM30\n",
        code(g)
    )
}

fn run(text: &str, c: &Config) -> Outcome {
    gcode_sim::run(text, "tap.nc", None, c).unwrap()
}

/// The lock errors that name T8.
fn locked_t8(o: &Outcome) -> usize {
    (o.report.issues.iter())
        .filter(|i| i.rule == "assumed-angle-tapping" && i.text.starts_with("T8 "))
        .count()
}

#[test]
fn every_tapping_code_of_every_control_locks_at_each_position() {
    let mut tested = 0;
    for control in CONTROLS {
        let c = cfg(control, "");
        let ctl = Dialect::by_name(control).unwrap().control;
        for &g in tapping_codes(ctl) {
            let what = format!("{control} {}", code(g));
            // T8 taps with the code on the line, then at a later position with no G word.
            let o = run(&program(g, 8, 8), &c);
            assert_eq!(locked_t8(&o), 1, "{what}: {:?}", o.report.issues);
            assert!(o.report.run.assumed_angles.is_empty(), "{what}");
            // T1 taps; T8 comes in by a tool change while the cycle is kept, and makes a hole.
            let o = run(&program(g, 1, 8), &c);
            if one_block_tapping(ctl).contains(&g) {
                // Group 00 in the facts (Haas G174, G184): not in force after its block, so T8
                // does not tap. The code is not interpreted, so the run fails all the same.
                assert_eq!(locked_t8(&o), 0, "{what}");
                assert!(
                    o.report
                        .issues
                        .iter()
                        .any(|i| i.rule == "code-not-interpreted")
                );
            } else {
                assert_eq!(locked_t8(&o), 1, "{what}: {:?}", o.report.issues);
                assert!(o.report.run.assumed_angles.is_empty(), "{what}");
            }
            assert!(o.report.errors >= 1, "{what}");
            // The tools list wins: no lock then.
            let o = run(&program(g, 1, 8), &cfg(control, "8 drill 6 angle=118"));
            assert_eq!(count(&o, "assumed-angle-tapping"), 0, "{what}");
            tested += 1;
        }
    }
    // LinuxCNC 3, PathPilot 3, FANUC 4, Centroid 2, Haas 6, grblHAL 3, Mach3 2, Mach4 4, Mazak 5,
    // Okuma 11.
    assert_eq!(tested, 43);
}

fn count(o: &Outcome, rule: &str) -> usize {
    o.report.issues.iter().filter(|i| i.rule == rule).count()
}

#[test]
fn a_kept_cycle_that_is_not_tapping_does_not_lock() {
    // The same program with G81: T8 drills its hole at X10 with the assumed angle.
    let o = run(&program(810, 1, 8), &cfg("fanuc", ""));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert_eq!(o.report.run.assumed_angles.len(), 1);
    assert!(common::h(&o.dexel, 10.0, 0.05) < -4.9);
}

#[test]
fn the_review_of_ea10f3a_finding_1_fails_as_on_main() {
    // FANUC: T1 (angle given) starts G84.2; T8 comes in and taps at X5 before G80.
    let text = "(T1 T1 118deg drill - DRILL D6)\n(T8 drill - DRILL D6)\nG21 G90 G17\nT1 M6\nS500 M3\nG0 X0. Y0. Z5.\nG84.2 X0. Y0. Z-5. R1. F100\nT8 M6\nX5. Y0. Z-5. R1. F100\nG80\nM30\n";
    let o = run(text, &cfg("fanuc", ""));
    assert_eq!(locked_t8(&o), 1, "{:?}", o.report.issues);
    assert!(!o.report.pass);
    assert!(o.report.run.assumed_angles.is_empty());
}

#[test]
fn a_tapping_code_that_is_not_run_moves_nothing_after_it() {
    // Haas G155 is kept as the motion in force: neither its block nor the X5 block after it is run
    // as the G0 before it (on main, a rapid into the stock to Z-5).
    let o = run(&program(1550, 1, 1), &cfg("haas", ""));
    assert_eq!(o.report.run.rapid_into_stock, 0, "{:?}", o.report.issues);
    assert_eq!(count(&o, "code-not-interpreted"), 1);
    assert!(!o.report.pass);
    // G33.1 is run (#16); the X5 and X10 blocks after it, with no motion code, are errors.
    let o = run(&program(331, 1, 1), &cfg("linuxcnc", ""));
    assert_eq!(o.report.run.rapid_into_stock, 0, "{:?}", o.report.issues);
    assert_eq!(count(&o, "code-not-interpreted"), 0);
    assert_eq!(count(&o, "rigid-tap"), 2);
    assert!(!o.report.pass);
}
