//! Which codes run as a drilling cycle on each control, and a cycle that keeps Z or R from the other
//! of G90 and G91 (#103). Provenance: our own programs, with results known by hand; the codes are
//! those of `data/ncfacts`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::dialect::{Dialect, known_codes};
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\n";
const OLDER: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "centroid", "haas"];

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn after_head(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None)
}

#[test]
fn a_decimal_cycle_code_that_no_fact_names_drills_no_hole() {
    for control in OLDER {
        for code in ["G81.1", "G84.2", "G85.5"] {
            let o = after_head(control, &format!("{code} X0. Y0. Z-3. R1. F100."));
            if control == "fanuc" && code == "G84.2" {
                assert_eq!(h(&o.dexel, 0.05, 0.05), -3.0);
                continue;
            }
            let found = errors(&o);
            assert!(
                found.contains(&("code-not-interpreted", 5)),
                "{control} {code}: {found:?}"
            );
            assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control} {code}");
        }
    }
}

#[test]
fn a_cycle_that_the_control_does_not_have_drills_no_hole() {
    // LinuxCNC: G76 is a lathe thread (p.960), G87 and G88 are not implemented (p.930). PathPilot:
    // no G74, G76 or G87 on a mill (Post Processor Guidelines p.1, p.5). Centroid: not in p.239-240.
    for (control, codes) in [
        ("linuxcnc", ["G76", "G87", "G88"]),
        ("tormach", ["G74", "G76", "G87"]),
        ("centroid", ["G86", "G87", "G88"]),
    ] {
        for code in codes {
            let o = after_head(control, &format!("{code} X0. Y0. Z-3. R1. F100."));
            assert!(
                errors(&o).contains(&("code-not-interpreted", 5)),
                "{control} {code}"
            );
            assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control} {code}");
        }
    }
}

#[test]
fn every_cycle_that_is_run_is_in_the_facts() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/data/ncfacts");
    for control in OLDER {
        let d = Dialect::by_name(control).unwrap();
        let known = known_codes(dir.as_ref(), &d).unwrap();
        for g in [730, 740, 760].into_iter().chain(810..=890) {
            assert!(
                !d.runs_cycle(g) || known.contains(&('G', g)),
                "{control} {g}"
            );
        }
        for g in [730, 810, 820, 830, 840, 850, 890] {
            assert!(d.runs_cycle(g), "{control} {g}");
        }
    }
}

#[test]
fn z_and_r_kept_from_the_other_distance_mode_are_an_error() {
    for control in OLDER {
        // Taken as distances, R is at Z6 and the bottom at Z2: the hole was not cut, in silence.
        // Haas keeps the levels: `tests/block_codes_controls.rs`.
        let o = after_head(control, "G99 G81 X0. Y0. Z-4. R1. F100.\nG91 X5.");
        if control != "haas" {
            assert_eq!(errors(&o), [("cycle", 6)], "{control}");
        }
        assert_eq!(h(&o.dexel, 0.05, 0.05), -4.0, "{control}");
        let o = after_head(control, "G91 G99 G81 X0. Y0. Z-5. R-4. F100.\nG90 X5.");
        assert_eq!(errors(&o), [("cycle", 6)], "{control}");
        // Only one of the two is given again.
        let o = after_head(control, "G99 G81 X0. Y0. Z-4. R1. F100.\nG91 X5. Z-5.");
        assert_eq!(errors(&o), [("cycle", 6)], "{control}");
    }
}

#[test]
fn z_and_r_of_the_same_mode_or_given_again_drill() {
    for control in OLDER {
        let o = after_head(control, "G99 G81 X0. Y0. Z-4. R1. F100.\nX8.");
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(h(&o.dexel, 8.05, 0.05), -4.0, "{control}");
        let o = after_head(control, "G98 G81 X0. Y0. Z-4. R1. F100.\nG91 X8. R-4. Z-5.");
        assert_eq!(errors(&o), [], "{control}: {:?}", o.report.issues);
        assert_eq!(h(&o.dexel, 8.05, 0.05), -4.0, "{control}");
        let o = after_head(control, "G91 G98 G81 X0. Y0. Z-5. R-4. F100.\nX8.");
        assert_eq!(errors(&o), [], "{control}: {:?}", o.report.issues);
        assert_eq!(h(&o.dexel, 8.05, 0.05), -4.0, "{control}");
    }
}
