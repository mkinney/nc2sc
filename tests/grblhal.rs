//! What grblHAL refuses (#3): a cycle without a word that it needs, a code that its document does not
//! give to a mill, and G53 without G0 or G1. Provenance: our own programs, with results known by
//! hand; the rules are those of `data/ncfacts/grblhal.jsonl`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

/// T1 is a 6 mm flat end mill, over X0 Y0. The head has 4 lines.
const HEAD: &str = "G21 G90 G17\nT1 M6\nM3 S1000\nG0 X0 Y0 Z5\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

#[test]
fn a_cycle_without_a_word_that_it_needs_makes_no_hole() {
    for line in [
        "G83 Z-2 R1 F100",
        "G73 Z-2 R1 F100",
        "G83 Z-2 R1 Q0 F100",
        "G82 Z-2 R1 F100",
        "G89 Z-2 R1 F100",
        "G81 R1 F100",
        "G81 Z-2 F100",
    ] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("cycle", 5)], "{line}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{line}");
    }
    // Another cycle code needs its own words.
    let p = format!("{HEAD}G81 Z-2 R1 F100\nG83 X10 Q1\nM30\n");
    let o = run("grblhal", &p, None);
    assert_eq!(errors(&o), [("cycle", 6)]);
    assert_eq!(h(&o.dexel, 10.05, 0.05), 0.0);
}

#[test]
fn a_cycle_that_g0_cancels_does_not_keep_its_words() {
    for cancel in ["G0 X5", "G0", "G80"] {
        let p = format!("{HEAD}G83 Z-2 R1 Q1 F100\n{cancel}\nG83 X10 Z-2 R1\nM30\n");
        let o = run("grblhal", &p, None);
        assert_eq!(errors(&o), [("cycle", 7)], "{cancel}");
        assert_eq!(h(&o.dexel, 10.05, 0.05), 0.0, "{cancel}");
    }
}

#[test]
fn a_cycle_that_goes_on_keeps_its_words() {
    for cycle in ["G83 Z-2 R1 Q1 F100", "G82 Z-2 R1 P0.5 F100"] {
        let code = &cycle[..3];
        let p = format!("{HEAD}{cycle}\nX10\n{code} X-10\nG80\nG0 Z5\nM30\n");
        let o = run("grblhal", &p, None);
        assert_eq!(errors(&o), [], "{cycle}: {:?}", o.report.issues);
        for x in [0.05, 10.05, -9.95] {
            assert_eq!(h(&o.dexel, x, 0.05), -2.0, "{cycle} at {x}");
        }
    }
}

#[test]
fn a_code_that_the_document_does_not_give_to_a_mill_is_an_error() {
    for line in [
        "M999", "M19", "M42 P1", "M3.1", "G54.9", "G54.04", "G64", "G9", "G97", "G8",
    ] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("not-on-control", 5)], "{line}");
        assert!(!o.report.pass, "{line}");
    }
    let own = "G61\nG40\nG49\nG50\nG54\nG59.3\nG94\nG4 P0.5\nM8\nM9\nM48\nM62 P1\nM0\nM1\nG92.1\nG80\nG0 Z4\n";
    let o = run("grblhal", &format!("{HEAD}{own}M2\n"), None);
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
}

#[test]
fn g53_needs_g0_or_g1_and_an_axis_in_its_block() {
    for line in ["G53 G2 X5 I2.5 F100", "G53 Z0", "G53 G0"] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [("not-on-control", 5)], "{line}");
    }
    for line in ["G53 G0 Z0", "G0 G53 X0 Y0", "G53 G1 Z0 F100"] {
        let o = run("grblhal", &format!("{HEAD}{line}\nM30\n"), None);
        assert_eq!(errors(&o), [], "{line}: {:?}", o.report.issues);
    }
}

#[test]
fn an_offset_block_under_a_kept_cycle_does_not_run_the_cycle() {
    // #63 counts a block with an axis word under a kept cycle as a run of the cycle. The Z of G43.1
    // is an offset (p.10), so T8, which has no shape, drills nothing in that block.
    let unknown = |block: &str| {
        let p = format!("{HEAD}G81 X0 Y0 Z-2 R1 F100\nT8 M6\n{block}\nG80\nM30\n");
        let o = run("grblhal", &p, None);
        errors(&o).iter().filter(|e| e.0 == "tool-unknown").count()
    };
    assert_eq!(unknown("G43.1 Z0"), 0);
    // The cycle stays in force for the next block, and a cycle code in the block counts.
    for block in ["G43.1 Z0\nX5", "G81 G43.1 Z0", "X5", "G81"] {
        assert_eq!(unknown(block), 1, "{block}");
    }
}

#[test]
fn cutter_compensation_needs_a_plugin_so_it_is_an_error_and_is_not_applied() {
    // p.9. LinuxCNC runs the same program with the offset of 3 mm (#1).
    let path = "X10\nY20\nG40 X0\nM30\n";
    for on in ["G41 D1", "G42 D1", "G41", "G42"] {
        let o = run("grblhal", &format!("{HEAD}G1 Z-1 F100\n{on} {path}"), None);
        assert_eq!(errors(&o), [("cutter-comp", 6)], "{on}");
        // The path is as programmed: the 6 mm tool cuts from X7 to X13.
        for (x, z) in [(6.55, 0.0), (7.45, -1.0), (12.55, -1.0), (13.45, 0.0)] {
            assert_eq!(h(&o.dexel, x, 10.05), z, "{on} at {x}");
        }
    }
}
