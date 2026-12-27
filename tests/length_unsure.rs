//! Cuts at a height that the tool length offset may not give (#154): with the offset of another tool,
//! after `G43 H0` or a G43 with no H, and after a machine position on FANUC. The programs are made up
//! for the tests.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity::{self, Error, Warning};

const SHARED: [&str; 8] = [
    "linuxcnc", "tormach", "fanuc", "haas", "centroid", "mazak", "mach3", "mach4",
];

/// `body` from line 5 on, above the stock at X0 Y0 with T1 (6 mm flat) turning and a feed.
fn program(control: &str, body: &str) -> Outcome {
    let text =
        format!("G21 G90 G17 G94\nT1 M6\nS1000 M3 F100.\nG0 X0. Y0. Z5.\n{body}G0 Z5.\nM30\n");
    run(control, &text, None)
}

fn found(control: &str, body: &str) -> Vec<(Severity, usize)> {
    let o = program(control, body);
    let all = (o.report.issues.iter()).filter(|i| i.rule == "length-cancelled");
    let mut all: Vec<_> = all.map(|i| (i.severity, i.line)).collect();
    all.sort_by_key(|i| i.1);
    all
}

const NONE: [(Severity, usize); 0] = [];

/// Lines 5 to 9: T1 cuts with its offset, then T5 is loaded.
const CHANGE: &str = "G43 H1 Z5.\nG1 Z-1.\nG0 Z5.\nT5 M6\nS1000 M3\n";

#[test]
fn a_tool_with_the_offset_of_the_tool_before_it() {
    for control in SHARED {
        // Only LinuxCNC has a fact that the offset stays at a tool change.
        let want = if control == "linuxcnc" {
            Error
        } else {
            Warning
        };
        let after = |rest: &str| found(control, &format!("{CHANGE}{rest}"));
        assert_eq!(
            after("G0 X0. Y0. Z5.\nG1 Z-1.\nG1 X5.\n"),
            [(want, 11)],
            "{control}"
        );
        // It takes its own, in a block of its own or beside the move.
        assert_eq!(after("G43 H5 Z5.\nG1 Z-1.\n"), NONE, "{control}");
        assert_eq!(after("G0 X0. Y0. Z5.\n"), NONE, "{control}: no cut");
    }
}

#[test]
fn a_third_tool_is_told_too_and_the_first_one_has_its_offset_again() {
    let body = format!(
        "{CHANGE}G0 X0. Y0. Z5.\nG1 Z-1.\nG0 Z5.\nT1 M6\nS1000 M3\nG0 Z5.\nG1 Z-1.\nG0 Z5.\n\
         T5 M6\nS1000 M3\nG0 Z5.\nG1 Z-1.\n"
    );
    assert_eq!(found("linuxcnc", &body), [(Error, 11), (Error, 21)]);
    assert_eq!(found("fanuc", &body), [(Warning, 11), (Warning, 21)]);
}

#[test]
fn an_offset_that_is_taken_for_the_next_tool() {
    for control in SHARED {
        for change in ["T5 M6 G43 H5\n", "G43 H5\nT5 M6\n"] {
            let body =
                format!("G43 H1 Z5.\nG1 Z-1.\nG0 Z5.\n{change}S1000 M3\nG0 Z5.\nG1 Z-1.\nG1 X5.\n");
            assert_eq!(found(control, &body), NONE, "{control} {change}");
        }
        // The same tool again keeps its offset.
        let body = "G43 H1 Z5.\nG1 Z-1.\nG0 Z5.\nT1 M6\nS1000 M3\nG0 Z5.\nG1 Z-1.\n";
        assert_eq!(found(control, body), NONE, "{control}");
    }
}

/// M61 names another tool and leaves the offset as it is (LinuxCNC p.982).
#[test]
fn m61_leaves_the_offset_too() {
    let body = "G43 H1 Z5.\nM61 Q5\nG0 Z5.\nG1 Z-1.\n";
    assert_eq!(found("linuxcnc", body), [(Error, 8)]);
    assert_eq!(found("tormach", body), [(Warning, 8)]);
    assert_eq!(found("linuxcnc", &body.replace("Q5", "Q5 G43")), NONE);
}

#[test]
fn a_tool_that_cuts_before_the_first_offset() {
    let body = "G1 Z-1.\nG1 X5.\nG0 Z5.\nT5 M6\nS1000 M3\nG43 H5 Z5.\nG1 Z-1.\n";
    for control in SHARED {
        assert_eq!(found(control, body), [(Warning, 5)], "{control}");
        // No tool of the program has one: tools that were set by hand.
        let none = body.replace("G43 H5", "G0");
        assert_eq!(found(control, &none), NONE, "{control}");
    }
    // H0 says that the tool has no length.
    for control in ["fanuc", "haas", "centroid", "mazak", "mach3"] {
        let zero = format!("G43 H0 Z5.\n{body}");
        assert_eq!(found(control, &zero), NONE, "{control}");
    }
}

#[test]
fn g43_h0_where_no_fact_says_what_it_is() {
    for control in SHARED {
        let unsure = matches!(control, "tormach" | "mach4");
        let want: &[_] = if unsure { &[(Warning, 7)] } else { &[] };
        let after = |rest: &str| found(control, &format!("G43 H1 Z5.\nG43 H0 Z5.\n{rest}"));
        if unsure || control == "linuxcnc" {
            assert_eq!(after("G1 Z-1.\nG1 X5.\n"), want, "{control}");
        }
        assert_eq!(after("G43 H1 Z5.\nG1 Z-1.\n"), NONE, "{control}");
        assert_eq!(after("G0 X5.\n"), NONE, "{control}");
    }
    // The first offset of the program too.
    assert_eq!(found("mach4", "G43 H0 Z5.\nG1 Z-1.\n"), [(Warning, 6)]);
    // After G49 the number is that of the spindle, whatever the H0 was.
    let off = "G43 H0 Z5.\nG49\nG1 Z-1.\n";
    assert_eq!(found("mach4", off), [(Error, 7)]);
    assert_eq!(found("grblhal", "G43 H0 Z5.\nG1 Z-1.\n"), [(Warning, 6)]);
}

#[test]
fn a_g43_with_no_h_is_read_by_the_fact_of_the_control() {
    for control in SHARED {
        let want: &[_] = match control {
            // That of the tool in the spindle.
            "linuxcnc" | "tormach" => &[],
            // The H in force: H1.
            "centroid" => &[],
            // Zero.
            "mach3" => &[(Error, 7)],
            _ => &[(Warning, 7)],
        };
        let body = "G43 H1 Z5.\nG43 Z5.\nG1 Z-1.\nG1 X5.\n";
        assert_eq!(found(control, body), want, "{control}");
    }
    // On Centroid the H in force can be H0, and G49 does not change it.
    let zero = "G43 H1 Z5.\nG43 H0\nG43 Z5.\nG1 Z-1.\n";
    assert_eq!(found("centroid", zero), [(Error, 8)]);
    let again = "G43 H1 Z5.\nG49\nG43 Z5.\nG1 Z-1.\n";
    assert_eq!(found("centroid", again), NONE);
    // With no H so far.
    let first = "G43 Z5.\nG1 Z-1.\n";
    for (control, want) in [
        ("centroid", &[(Warning, 6)][..]),
        ("fanuc", &[(Warning, 6)]),
        ("linuxcnc", &[]),
        ("mach3", &[]),
    ] {
        assert_eq!(found(control, first), want, "{control}");
    }
}

/// A tool change with a G43 that has no H: on Centroid that is still the offset of the old tool.
#[test]
fn a_g43_with_no_h_after_a_tool_change() {
    let body = format!("{CHANGE}G43 Z5.\nG1 Z-1.\n");
    assert_eq!(found("linuxcnc", &body), NONE);
    let o = program("centroid", &body);
    let other = (o.report.issues.iter()).find(|i| i.rule == "length-offset-number");
    assert_eq!(other.map(|i| i.line), Some(10));
}

#[test]
fn a_cut_after_a_machine_position_on_fanuc() {
    for home in ["G91 G28 Z0.", "G91 G30 Z0.", "G53 G0 Z0."] {
        let after = |control: &str, rest: &str| {
            let body = format!("G43 H1 Z5.\nG1 Z-1.\n{home}\nG90\n{rest}");
            found(control, &body)
        };
        let cut = "G0 X0. Y0. Z5.\nG1 Z-1.\nG1 X5.\n";
        assert_eq!(after("fanuc", cut), [(Warning, 10)], "{home}");
        for control in ["linuxcnc", "haas", "centroid", "mazak", "mach3", "mach4"] {
            assert_eq!(after(control, cut), NONE, "{control} {home}");
        }
        // An H, a G43, or no cut.
        for rest in [
            "G43 H1 Z5.\nG1 Z-1.\n",
            "G0 H1 Z5.\nG1 Z-1.\n",
            "G0 X0. Y0. Z5.\n",
        ] {
            assert_eq!(after("fanuc", rest), NONE, "{home} {rest}");
        }
        // G49 still cancels.
        assert_eq!(after("fanuc", "G49\nG1 Z-1.\n"), [(Error, 10)], "{home}");
    }
    // The other axes keep the offset of Z.
    let body = "G43 H1 Z5.\nG91 G28 X0. Y0.\nG90\nG0 X0. Y0.\nG1 Z-1.\n";
    assert_eq!(found("fanuc", body), NONE);
}

/// What a usual program does between two tools.
#[test]
fn an_ordinary_program_has_no_finding() {
    for control in SHARED {
        let body = "G43 H1 Z5.\nG1 Z-1.\nG0 Z5.\nG91 G28 Z0.\nG90\nT5 M6\nS1000 M3\nG0 X0. Y0.\n\
                    G43 H5 Z5.\nG1 Z-1.\nG0 Z5.\nG91 G28 Z0.\nG28 X0. Y0.\nG90\n";
        assert_eq!(found(control, body), NONE, "{control}");
    }
}
