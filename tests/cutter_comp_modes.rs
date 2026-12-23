//! What a control does not take while cutter compensation is on (#1): rapids in a row, a work offset,
//! a canned cycle with no axis word, tool 0 without a D word, and the stops and leads of Haas.
//! Provenance: programs and expected values written by us for these tests; the rule of each case is
//! in `src/comp_words.rs`, with its manual page.

mod common;

use common::config;
use gcode_sim::{Outcome, tools};

/// T1 is a 6 mm flat end mill, over X0 Y0 at Z-1. The head has 6 lines.
const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F200.\nG1 F500.\n";
const ON: &str = "G41 D1 G1 X10. Y0.\nG1 Y10.\n";

fn run(control: &str, body: &str) -> Outcome {
    let text = format!("{HEAD}{body}");
    gcode_sim::run(&text, "test.nc", None, &config(control)).unwrap()
}

/// The `cutter-comp` errors: line and text.
fn errors(o: &Outcome) -> Vec<(usize, String)> {
    let found = o.report.issues.iter().filter(|i| i.rule == "cutter-comp");
    found.map(|i| (i.line, i.text.clone())).collect()
}

/// One `cutter-comp` error at `line` that says `text`, and the run fails.
fn refused(control: &str, body: &str, line: usize, text: &str) {
    let o = run(control, body);
    let found = errors(&o);
    assert_eq!(found.len(), 1, "{control} {body}: {found:?}");
    assert_eq!(found[0].0, line, "{control} {body}: {found:?}");
    assert!(found[0].1.contains(text), "{control} {body}: {found:?}");
    assert!(!o.report.pass, "{control} {body}");
}

/// LinuxCNC p.902: of rapids in a row after G41, only the last one is compensated.
#[test]
fn rapids_in_a_row_are_refused() {
    let text = "G0 after G0";
    let lead = "G41 D1 G0 X10.\nG0 Y10.\nG1 Y20.\nG40 X0.\nM30\n";
    refused("linuxcnc", lead, 8, text);
    let later = format!("{ON}G0 X0.\nG0 Y20.\nG1 X-10.\nG40 X-20.\nM30\n");
    refused("linuxcnc", &later, 10, text);
    refused("tormach", &later, 10, text);
    // One rapid is followed, and so is a rapid before G41 or as the lead-out.
    let one = "G0 X-1.\nG41 D1 G0 X10.\nG1 Y20.\nG0 X0.\nG40 G0 X-10.\nM30\n";
    assert_eq!(errors(&run("linuxcnc", one)), vec![]);
}

/// LinuxCNC p.955 and PathPilot (KB 1100MX p.12): an alarm. No fact says that the others follow it.
#[test]
fn a_work_offset_while_it_is_on_is_refused() {
    for control in ["linuxcnc", "tormach", "fanuc", "centroid", "haas"] {
        for code in ["G54", "G55", "G59", "G54.1 P2"] {
            let body = format!("{ON}{code}\nG40 G1 X0.\nM30\n");
            refused(control, &body, 9, "a work offset");
        }
    }
    let same_block = "G55 G41 D1 G1 X10.\nG1 Y10.\nG40 G1 X0.\nM30\n";
    refused("linuxcnc", same_block, 7, "a work offset");
    // Before G41, and from G40 on, it is no fault.
    let around = format!("G55\n{ON}G40\nG54\nG1 X0.\nM30\n");
    assert_eq!(errors(&run("linuxcnc", &around)), vec![]);
    let with_g40 = format!("{ON}G40 G54 G1 X0.\nM30\n");
    assert_eq!(errors(&run("linuxcnc", &with_g40)), vec![]);
}

/// LinuxCNC p.963 and PathPilot (KB 1100MX p.16): an alarm, also when the block names no axis.
#[test]
fn a_canned_cycle_with_no_axis_word_is_refused() {
    for control in ["linuxcnc", "tormach", "fanuc", "centroid", "haas"] {
        for code in ["G81 R1.", "G73", "G89"] {
            let body = format!("{ON}{code}\nG80\nG40 G1 X0.\nM30\n");
            refused(control, &body, 9, "a canned cycle");
        }
    }
    // G80 alone changes nothing.
    let g80 = format!("{ON}G80\nG40 G1 X0.\nM30\n");
    assert_eq!(errors(&run("linuxcnc", &g80)), vec![]);
}

/// T0 is an empty spindle or a tool, by the kind of tool changer (LinuxCNC p.996).
#[test]
fn tool_zero_without_a_d_word_is_refused() {
    for control in ["linuxcnc", "tormach"] {
        let mut cfg = config(control);
        cfg.tools = tools::parse_table("0 flat 6").unwrap();
        let text = format!(
            "{}G41 G1 X10.\nY10.\nG40 X0.\nM30\n",
            HEAD.replace("T1", "T0")
        );
        let o = gcode_sim::run(&text, "test.nc", None, &cfg).unwrap();
        let found = errors(&o);
        assert_eq!(found.len(), 1, "{control}: {found:?}");
        assert!(found[0].1.contains("tool 0"), "{control}: {found:?}");
        assert!(!o.report.pass);
    }
}

/// Haas 96-8210 p.249: no stop and no end while it is on; p.344: no G103. FANUC B-64694EN-2/01
/// p.145: the program ends with it off.
#[test]
fn a_stop_or_an_end_while_it_is_on_is_refused() {
    let off = "G40 G1 X0.\nM30\n";
    for code in ["M0", "M1"] {
        refused(
            "haas",
            &format!("{ON}{code}\n{off}"),
            9,
            "M0, M1, M2 or M30",
        );
        assert_eq!(errors(&run("fanuc", &format!("{ON}{code}\n{off}"))), vec![]);
    }
    refused("haas", &format!("{ON}G103 P1\n{off}"), 9, "G103");
    for code in ["M2", "M30"] {
        refused("haas", &format!("{ON}{code}\n"), 9, "M0, M1, M2 or M30");
        refused("fanuc", &format!("{ON}{code}\n"), 9, "M2 or M30");
        assert_eq!(errors(&run("linuxcnc", &format!("{ON}{code}\n"))), vec![]);
    }
    assert_eq!(errors(&run("haas", &format!("{ON}{off}"))), vec![]);
}

/// Haas 96-8210 p.256 and p.364: the lead-in and the lead-out are longer than the radius (3 mm).
#[test]
fn a_haas_lead_that_is_not_longer_than_the_radius_is_refused() {
    let text = "not longer than the tool radius";
    for x in ["2.9", "3."] {
        let lead_in = format!("G41 D1 G1 X{x}\nG1 Y10.\nG40 X-7.\nM30\n");
        refused("haas", &lead_in, 7, text);
    }
    refused("haas", &format!("{ON}G40 G1 X7.\nM30\n"), 9, text);
    let near = "G41 D1 G1 X3.1\nG1 Y10.\nG40 X0.\nM30\n";
    assert_eq!(errors(&run("haas", near)), vec![]);
}
