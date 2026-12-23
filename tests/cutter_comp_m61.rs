//! M61 Q<n> on LinuxCNC and PathPilot names the tool in the spindle (#1): the cut, and the radius of
//! a G41 with no D word, are those of tool n.
//! Provenance: programs written by us for these tests; the rule is LinuxCNC 2.9.7 p.982 and
//! PathPilot KB 1100MX p.21 (`data/ncfacts`).

mod common;

use common::config;
use gcode_sim::Outcome;

/// T1 is 6 mm and T5 is 10 mm. The head has 7 lines with a one-line `tool`.
fn run(control: &str, tool: &str, body: &str) -> Outcome {
    let text = format!(
        "G21 G90 G17\nT1 M6\n{tool}\nS8000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F200.\nG1 F500.\n{body}"
    );
    gcode_sim::run(&text, "test.nc", None, &config(control)).unwrap()
}

const FAMILY: [&str; 2] = ["linuxcnc", "tormach"];
const COMP: &str = "G41 G1 X10.\nG1 Y15.\nG40 G1 X0.\nG0 Z5.\nM30\n";
const PLAIN: &str = "G1 X10.\nG1 Y15.\nG1 X0.\nG0 Z5.\nM30\n";

#[test]
fn m61_cuts_with_the_tool_that_q_names() {
    for control in FAMILY {
        for body in [COMP, PLAIN] {
            let set = run(control, "M61 Q5", body);
            let changed = run(control, "T5 M6", body);
            for o in [&set, &changed] {
                assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
            }
            assert!(set.dexel.h == changed.dexel.h, "{control}: {body}");
            let first = run(control, "", body);
            assert!(set.dexel.h != first.dexel.h, "{control}: {body}");
        }
    }
}

/// Q is needed and is zero or more: otherwise the tool is not known, and the run fails.
#[test]
fn m61_without_a_tool_number_does_not_keep_the_old_tool() {
    for control in FAMILY {
        for tool in ["M61", "M61 Q-1", "M61 Q1.5", "M61 Q9"] {
            for body in [COMP, PLAIN] {
                assert!(!run(control, tool, body).report.pass, "{control}: {tool}");
            }
        }
    }
}

#[test]
fn m61_while_compensation_is_on_is_refused() {
    let body = "G41 D1 G1 X10.\nG1 Y15.\nM61 Q5\nG40 G1 X0.\nG0 Z5.\nM30\n";
    for control in FAMILY {
        let o = run(control, "", body);
        let found = o.report.issues.iter().filter(|i| i.rule == "cutter-comp");
        let found: Vec<_> = found.map(|i| (i.line, i.text.as_str())).collect();
        assert_eq!(found.len(), 1, "{control}: {found:?}");
        assert_eq!(found[0].0, 10, "{control}: {found:?}");
        assert!(found[0].1.contains("a tool change"), "{control}: {found:?}");
        assert!(!o.report.pass, "{control}");
    }
}

/// M61 is a relay on Haas (96-8210 p.480) and an output on Centroid (CNC12 mill manual p.218).
#[test]
fn m61_sets_no_tool_on_haas_and_centroid() {
    for control in ["haas", "centroid"] {
        let set = run(control, "M61", PLAIN);
        assert!(set.dexel.h == run(control, "", PLAIN).dexel.h, "{control}");
    }
}
