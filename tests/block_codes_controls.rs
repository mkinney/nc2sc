//! Rules of single controls for the codes of a block (#100, #102, #103): Mach3's modal groups, the
//! one-shot group, Centroid's `:` comments, a call with a decimal, and the Haas row of holes in G91.
//! Provenance: our own programs, with results known by hand; the rules are those of
//! `src/block_codes.rs` and `src/cycles.rs`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

/// T1 is a 6 mm flat end mill, over X0 Y0. The head has 4 lines.
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn after_head(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nM30\n"), None)
}

#[test]
fn mach3_refuses_two_words_of_one_group() {
    for line in [
        "G80 G0 X5.",
        "G1 G1 X5. F100.",
        "M7 M9",
        "M0 M1",
        "M48 M49",
        "M3 M3",
        "G4 P1. G53 G0 Z0.",
    ] {
        let found = errors(&after_head("mach3", line));
        assert!(found.contains(&("modal-group", 5)), "{line}: {found:?}");
    }
    for line in [
        "G80",
        "G17 G40 G49 G80 G90 G94",
        "M3 M8",
        "G0 G40 G49 G90 X5.",
    ] {
        assert_eq!(errors(&after_head("mach3", line)), [], "{line}");
    }
}

#[test]
fn two_one_shot_codes_in_a_block_are_an_error() {
    for control in [
        "linuxcnc", "tormach", "fanuc", "centroid", "haas", "mach3", "mach4",
    ] {
        for line in ["G4 P1. G53 G0 Z0.", "G53 G4 P1. G0 Z0.", "G4 P1. G28 Z0."] {
            let found = errors(&after_head(control, line));
            assert!(
                found.contains(&("modal-group", 5)),
                "{control} {line}: {found:?}"
            );
        }
        for line in ["G4 P1.", "G53 G0 Z0.", "G91 G28 Z0.\nG90"] {
            let found = errors(&after_head(control, line));
            let clash = found.iter().any(|e| e.0 == "modal-group");
            assert!(!clash, "{control} {line}: {found:?}");
        }
    }
    // Haas has more codes in the group (96-8210 p.351-354).
    let found = errors(&after_head("haas", "G187 P1 G53 G0 Z0."));
    assert!(found.contains(&("modal-group", 5)), "{found:?}");
}

#[test]
fn a_line_that_starts_with_a_colon_is_a_comment_on_centroid() {
    for line in [": 123", ": first part", ": PART 7", ": G1 Z-1. F100.", ":"] {
        let o = after_head("centroid", line);
        assert_eq!(errors(&o), [], "{line}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{line}");
    }
    // Not in the first column, or on another control, it is no comment.
    for line in [" : 123", " : first part", "N5 : G1 Z-1. F100."] {
        assert!(!errors(&after_head("centroid", line)).is_empty(), "{line}");
    }
    for line in [": 123", ": first part"] {
        assert!(!errors(&after_head("fanuc", line)).is_empty(), "{line}");
    }
}

#[test]
fn a_call_or_a_return_with_a_decimal_is_not_run() {
    let called = |call: &str, back: &str| {
        format!("{HEAD}{call}\nG0 X9.\nM30\nO2000\nG1 Z-2. F100.\nG0 Z5.\n{back}\n")
    };
    for control in ["linuxcnc", "tormach", "fanuc", "haas"] {
        let o = run(control, &called("M98 P2000", "M99"), None);
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), -2.0, "{control}");
        let o = run(control, &called("M98.01 P2000", "M99"), None);
        assert_eq!(errors(&o), [("code-not-interpreted", 5)], "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control}");
        let found = errors(&run(control, &called("M98 P2000", "M99.01"), None));
        assert!(
            found.contains(&("subprogram", 8)),
            "{control}: no return, {found:?}"
        );
    }
}

/// The form of the example of the Haas Mill Programming Workbook p.78, in numbers of our own.
#[test]
fn a_haas_row_of_holes_in_g91_keeps_the_levels_of_g90() {
    let row = "G20 G90 G17\nT1 M06\nG54 G00 X0. Y0.\nS1000 M03\nG43 H01 Z1.0\n\
               G81 G99 Z-0.3 R0.1 F6.5\nG91 X-0.2756 L2\nG90 G80 G00 Z1.0\nM30\n";
    for level in ["G99", "G98"] {
        let o = run("haas", &row.replace("G99", level), None);
        assert_eq!(errors(&o), [], "{level}: {:?}", o.report.issues);
        for hole in [0.0, -0.2756 * 25.4, -2.0 * 0.2756 * 25.4] {
            let at = h(&o.dexel, hole + 0.05, 0.05);
            assert!((at + 0.3 * 25.4).abs() < 1e-9, "{level} {hole}: {at}");
        }
    }
    // The page is of Haas, so the others still ask for Z and R.
    for control in ["linuxcnc", "tormach", "fanuc", "centroid"] {
        let found = errors(&run(control, row, None));
        assert!(found.contains(&("cycle", 7)), "{control}: {found:?}");
    }
}

/// The travel check takes the levels of the G91 row as those of the same row written in G90.
#[test]
fn the_travel_of_a_haas_row_is_the_same_in_g91_and_g90() {
    let reach = |level: &str, row: &str| {
        let lines = format!("G54 {level} G81 Z-8. R2. F100.\n{row}\nG90 G80 G0 Z5.");
        let mut cfg = common::config("haas");
        let offsets = ["G54=-250,-200,-95".to_string()];
        let lengths = ["T1=0".to_string(), "T0=0".to_string()];
        // The bottom of the holes, Z-103 on the machine, is past the limit.
        cfg.travel = Travel::parse(Some("-500,-400,-100,0,0,0"), &offsets, &lengths).unwrap();
        let o = gcode_sim::run(&format!("{HEAD}{lines}\nM30\n"), "t.nc", None, &cfg).unwrap();
        let spans: Vec<_> = (o.report.travel.as_ref().unwrap().extents_mm.iter())
            .map(|e| (e.axis, e.span.min, e.span.max))
            .collect();
        let mut rules: Vec<_> = errors(&o).iter().map(|e| e.0).collect();
        rules.dedup();
        (spans, rules)
    };
    for level in ["G98", "G99"] {
        let (spans, rules) = reach(level, "G91 X-7. L2");
        assert_eq!(rules, ["travel"], "{level}");
        assert!(spans.contains(&("Z", -8.0, 5.0)), "{level}: {spans:?}");
        assert_eq!((spans, rules), reach(level, "X-7.\nX-14."), "{level}");
    }
}

#[test]
fn a_haas_cycle_that_the_page_does_not_cover_is_still_an_error() {
    let first = "G99 G81 X0. Y0. Z-4. R1. F100.\n";
    for next in ["G91 X5. Z-5.", "G91 X5. R-4.", "G91 G83 X5. Q1."] {
        let o = after_head("haas", &format!("{first}{next}\nG90 G80"));
        assert_eq!(errors(&o), [("cycle", 6)], "{next}");
    }
    let o = after_head("haas", "G91 G99 G81 X0. Y0. Z-5. R-4. F100.\nG90 X5.\nG80");
    assert_eq!(errors(&o), [("cycle", 6)]);
}
