//! Cuts that passed with no message (#114): with no feed in force, and after the tool length offset
//! is cancelled. And an H that is not the tool number. The programs are made up for the tests.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity::{self, Error, Note, Warning};

/// The controls of the shared reader that do not refuse the block themselves.
const SHARED: [&str; 8] = [
    "linuxcnc", "tormach", "fanuc", "haas", "centroid", "mazak", "mach3", "mach4",
];

/// `body` from line 5 on, above the stock at X0 Y0 with T1 (6 mm flat) turning.
fn program(control: &str, body: &str) -> Outcome {
    let text = format!("G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X0. Y0. Z5.\n{body}G0 Z5.\nM30\n");
    run(control, &text, None)
}

/// The findings of a rule, by line: the report puts the errors first.
fn found(o: &Outcome, rule: &str) -> Vec<(Severity, usize)> {
    let all = o.report.issues.iter().filter(|i| i.rule == rule);
    let mut all: Vec<_> = all.map(|i| (i.severity, i.line)).collect();
    all.sort_by_key(|i| i.1);
    all
}

/// Of a missing or zero F in G1 to G3: an error where a fact says so.
fn of_cut(control: &str) -> Severity {
    match control {
        "linuxcnc" | "tormach" | "fanuc" => Error,
        _ => Warning,
    }
}

const NONE: [(Severity, usize); 0] = [];

#[test]
fn a_cut_with_no_feed_is_reported() {
    for control in SHARED {
        for body in [
            "G1 Z-1.\nG1 X5.\n",
            "G1 Z-1. F0\nG1 X5.\n",
            "G1 Z-1. F-100.\nG1 X5.\n",
        ] {
            let o = program(control, body);
            let want = [(of_cut(control), 5)];
            assert_eq!(found(&o, "feed-unset"), want, "{control} {body}");
        }
        // An arc in the air too.
        let o = program(control, "G2 X10. Y0. I5. J0.\n");
        assert_eq!(found(&o, "feed-unset"), [(of_cut(control), 5)], "{control}");
        // F in its own block or an earlier one, and a rapid that needs none.
        for body in [
            "G1 Z-1. F100.\nG1 X5.\n",
            "F100.\nG1 Z-1.\n",
            "G0 X5.\n",
            "F100.\nG94 G1 Z-1.\n",
        ] {
            let o = program(control, body);
            assert_eq!(found(&o, "feed-unset"), NONE, "{control} {body}");
        }
    }
}

/// Only Okuma reads the F of a G4 block as the time (P200M p.53); on the others it is the feed.
#[test]
fn the_f_beside_a_dwell_is_the_feed_but_on_okuma() {
    for control in SHARED {
        let o = program(control, "G4 P1 F100.\nG1 Z-1.\n");
        assert_eq!(found(&o, "feed-unset"), NONE, "{control}");
        let o = program(control, "G4 P1 F0\nG1 Z-1.\n");
        assert_eq!(found(&o, "feed-unset"), [(of_cut(control), 6)], "{control}");
    }
    let okuma =
        "G21 G90 G17 G94\nG15 H1\nT1 M6\nS1000 M3\nG0 X0. Y0.\nG56 H1 Z5.\nG4 F1.\nG1 Z-1.\nM2\n";
    let o = run("okuma", okuma, None);
    assert_eq!(found(&o, "feed-unset"), [(Warning, 8)]);
}

#[test]
fn a_feed_mode_that_changes_needs_a_new_f() {
    for control in SHARED {
        // Only LinuxCNC and PathPilot have a fact for it.
        let want = match control {
            "linuxcnc" | "tormach" => Error,
            _ => Warning,
        };
        let o = program(control, "G1 Z-1. F100.\nG95\nG1 X5.\nG1 X6. F0.1\nG1 X7.\n");
        assert_eq!(found(&o, "feed-unset"), [(want, 7)], "{control}");
    }
    // After G93 the F of its blocks does not stay.
    let o = program("linuxcnc", "G93 G1 Z-1. F10.\nG94\nG1 X5.\n");
    assert_eq!(found(&o, "feed-unset"), [(Error, 7)]);
    // In G93 the missing F has its own rule.
    let o = program("linuxcnc", "G93\nG1 Z-1.\n");
    assert_eq!(found(&o, "feed-unset"), NONE);
    assert_eq!(found(&o, "inverse-time"), [(Error, 6)]);
}

#[test]
fn a_cycle_with_no_feed_is_reported() {
    let body = "G99 G81 X5. Y5. Z-2. R1.\nX8.\nG80\n";
    for control in SHARED {
        // The facts of LinuxCNC and PathPilot are of G1 to G3.
        let want = if control == "fanuc" { Error } else { Warning };
        let o = program(control, body);
        assert_eq!(found(&o, "feed-unset"), [(want, 5)], "{control}");
    }
}

#[test]
fn grbl_refuses_the_block_itself() {
    for control in ["grbl", "grblhal"] {
        let o = program(control, "G1 Z-1.\n");
        assert_eq!(found(&o, "feed-unset"), NONE, "{control}");
        assert_eq!(found(&o, "block-refused"), [(Error, 5)], "{control}");
    }
}

#[test]
fn okuma_and_sinumerik_say_it_too() {
    let okuma = "G21 G90 G17 G94\nG15 H1\nT1 M6\nS1000 M3\nG0 X0. Y0.\nG56 H1 Z5.\nG1 Z-1.\nM2\n";
    let o = run("okuma", okuma, None);
    assert_eq!(found(&o, "feed-unset"), [(Warning, 7)]);
    let siemens = "G71 G90 G17 G94 G54\nT1 M6\nS1000 M3\nG0 X0 Y0 Z5\nG1 Z-1\nM30\n";
    let o = run("sinumerik", siemens, None);
    assert_eq!(found(&o, "feed-unset"), [(Warning, 5)]);
}

const LENGTH: &str = "length-cancelled";

#[test]
fn a_cut_after_the_length_offset_is_cancelled_is_reported() {
    for control in SHARED {
        let after = |rest: &str| {
            let body = format!("G43 H1 Z5.\nG1 Z-1. F100.\nG49\n{rest}");
            found(&program(control, &body), LENGTH)
        };
        // Only X and Y: a warning, once.
        assert_eq!(after("G1 X5.\nG1 X6.\n"), [(Warning, 8)], "{control}");
        // Z in G90 is now of the spindle: an error, also when a rapid gave it.
        assert_eq!(after("G1 X5. Z-1.\n"), [(Error, 8)], "{control}");
        assert_eq!(after("G0 Z5.\nG1 X5.\n"), [(Error, 9)], "{control}");
        assert_eq!(
            after("G1 X5.\nG1 Z-2.\n"),
            [(Warning, 8), (Error, 9)],
            "{control}"
        );
        // A step in G91 starts from where the tool is.
        assert_eq!(after("G91 G1 Z-1.\nG90\n"), [(Warning, 8)], "{control}");
        // With G43 again, or with rapids only, nothing.
        assert_eq!(after("G43 H1 Z5.\nG1 Z-1.\n"), NONE, "{control}");
        assert_eq!(after("G0 Z50.\nG0 X5.\n"), NONE, "{control}");
    }
}

/// Okuma has G56 and G53, and refuses a move of Z after G53 itself.
#[test]
fn okuma_says_it_with_its_own_codes() {
    let program = |h: &str, rest: &str| {
        let head = "G21 G90 G17 G94\nG15 H1\nT1 M6\nS1000 M3\nG0 X0. Y0.\n";
        let text = format!("{head}G56 H{h} Z5.\nG1 Z-1. F100.\n{rest}M2\n");
        run("okuma", &text, None)
    };
    let other = "length-offset-number";
    assert_eq!(found(&program("2", "G1 X5.\n"), other), [(Note, 6)]);
    assert_eq!(found(&program("1", "G1 X5.\n"), other), NONE);
    for (rest, line) in [
        ("G53\nG1 X5.\nG1 X6.\n", 9),
        ("G56 H0\nG1 X5.\n", 9),
        ("G53 G1 X5.\n", 8),
    ] {
        let o = program("1", rest);
        assert_eq!(found(&o, LENGTH), [(Warning, line)], "{rest}");
        assert_eq!(found(&o, "tool-length"), NONE, "{rest}");
    }
    for rest in ["G1 X5.\n", "G53\nG56 H1\nG1 X5.\n", "G53\nG56 H1 G1 X5.\n"] {
        assert_eq!(found(&program("1", rest), LENGTH), NONE, "{rest}");
    }
    let o = program("1", "G53\nG1 Z-2.\n");
    assert_eq!(found(&o, LENGTH), NONE);
    assert_eq!(found(&o, "tool-length"), [(Error, 9)]);
}

#[test]
fn a_program_that_takes_no_length_offset_is_left_alone() {
    for control in SHARED {
        let o = program(control, "G49\nG1 Z-1. F100.\nG1 X5.\n");
        assert_eq!(found(&o, LENGTH), NONE, "{control}");
    }
}

#[test]
fn another_tool_with_no_length_offset_is_a_warning() {
    let body = "G43 H1 Z5.\nG49\nT5 M6\nS1000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F100.\n";
    for control in ["linuxcnc", "fanuc", "haas", "mach3"] {
        let o = program(control, body);
        assert_eq!(found(&o, LENGTH), [(Warning, 10)], "{control}");
    }
    let good = body.replace("Y0. Z5.", "Y0.\nG43 H5 Z5.");
    for control in ["linuxcnc", "fanuc", "haas", "mach3"] {
        let o = program(control, &good);
        assert_eq!(found(&o, LENGTH), NONE, "{control}");
    }
}

#[test]
fn h0_cancels_where_a_fact_says_so() {
    let body = "G43 H1 Z5.\nG43 H0\nG1 Z-1. F100.\n";
    for control in SHARED {
        // On LinuxCNC H0 is the offset of the tool in the spindle; no fact for PathPilot and Mach4.
        let want: &[_] = match control {
            "linuxcnc" => &[],
            "tormach" | "mach4" => &[(Warning, 7)],
            _ => &[(Error, 7)],
        };
        assert_eq!(found(&program(control, body), LENGTH), want, "{control}");
    }
    // H alone is enough where it stays in force.
    let bare = "G43 H1 Z5.\nG0 H0 Z5.\nG1 Z-1. F100.\n";
    for control in ["fanuc", "haas", "centroid"] {
        assert_eq!(
            found(&program(control, bare), LENGTH),
            [(Error, 7)],
            "{control}"
        );
    }
}

/// H0 selects a length of zero and leaves G43 on, so the next H takes its offset. After a G49 it
/// does not.
#[test]
fn an_h_after_h0_takes_the_offset_again() {
    let cut = "G0 H1 Z5.\nG1 Z-1. F100.\n";
    for control in ["haas", "mazak", "mach3"] {
        // No fact says that G43 stays on after H0 here, so the cut is a warning, not an error.
        let o = program(control, &format!("G43 H1 Z5.\nG43 H0\n{cut}"));
        assert_eq!(found(&o, LENGTH), [(Warning, 8)], "{control}");
        let o = program(control, &format!("G43 H1 Z5.\nG43 H0\nG49\n{cut}"));
        assert_eq!(found(&o, LENGTH), [(Error, 9)], "{control}");
    }
    for control in ["fanuc", "centroid", "haas"] {
        let again: &[_] = if control == "haas" {
            &[(Warning, 8)]
        } else {
            &[]
        };
        for zero in ["G43 H0", "G0 H0 Z5."] {
            let o = program(control, &format!("G43 H1 Z5.\n{zero}\n{cut}"));
            assert_eq!(found(&o, LENGTH), again, "{control} {zero}");
        }
        for (off, line) in [
            ("G49", 8),
            ("G43 H0\nG49", 9),
            ("G49\nG43 H0\nG49", 10),
            // The offset that came back is cancelled again.
            ("G43 H0\nG0 H1 Z5.\nG49", 10),
        ] {
            let o = program(control, &format!("G43 H1 Z5.\n{off}\n{cut}"));
            assert_eq!(found(&o, LENGTH), [(Error, line)], "{control} {off}");
        }
        // A first G43 with H0 is no offset, the H after it is one.
        let o = program(control, &format!("G43 H0\n{cut}G49\nG1 X5. Z-1.\n"));
        assert_eq!(found(&o, LENGTH), [(Error, 9)], "{control}");
    }
}

#[test]
fn a_machine_move_after_g49_is_no_cut() {
    for control in ["linuxcnc", "haas", "fanuc"] {
        let o = program(control, "G43 H1 Z5.\nG49\nG91 G28 Z0.\nG90\n");
        assert_eq!(found(&o, LENGTH), NONE, "{control}");
    }
}

#[test]
fn an_h_that_is_not_the_tool_number_is_a_note() {
    for control in SHARED {
        let h = |n: &str| {
            let o = program(control, &format!("G43 H{n} Z5.\nG43 H{n} Z6.\n"));
            found(&o, "length-offset-number")
        };
        assert_eq!(h("2"), [(Note, 5)], "{control}");
        assert_eq!(h("1"), NONE, "{control}");
    }
}
