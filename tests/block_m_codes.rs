//! Two M codes in a block on a control that takes one, M19 beside M3 or M4, and what the warning of a
//! FANUC number after `:` says (#148). Provenance: our own programs, with results known by hand; the
//! rules are those of `src/block_m_codes.rs`.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity::{self, Error, Warning};

/// T1 is a 6 mm flat end mill, over X0 Y0. The head has 4 lines.
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\n";
/// The controls whose facts allow one M code in a block.
const ONE: [&str; 3] = ["haas", "centroid", "mach4"];

fn issues(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == severity)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn after_head(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nM30\n"), None)
}

#[test]
fn two_m_codes_in_a_block_are_one_error_where_the_control_takes_one() {
    for control in ONE {
        for line in [
            "M3 M8",
            "M8 M3 S900",
            "T1 M6 M6\nM3",
            "T1 M6 M3",
            "M5 M9",
            "M8 M8",
            "M3 M7 M8",
            "M19 M3",
            "M5 M19\nM3",
        ] {
            let o = after_head(control, line);
            assert_eq!(
                issues(&o, Error),
                [("one-m-code", 5)],
                "{control} {line}: {:?}",
                o.report.issues
            );
            assert!(!o.report.pass, "{control} {line}");
        }
        // One in each block is good.
        for line in ["M8\nM3", "T1 M6\nM3\nM8", "M9\nM5"] {
            assert_eq!(
                issues(&after_head(control, line), Error),
                [],
                "{control} {line}"
            );
        }
    }
    // The others take M codes of different groups in one block, or no fact forbids it.
    for control in ["linuxcnc", "tormach", "fanuc", "mach3", "mazak"] {
        let found = issues(&after_head(control, "M3 M8"), Error);
        let ours = found.iter().any(|e| e.0 == "one-m-code");
        assert!(!ours, "{control}: {found:?}");
    }
}

#[test]
fn two_codes_of_the_spindle_group_keep_their_own_error() {
    for control in ONE {
        let found = issues(&after_head(control, "M3 M5"), Error);
        assert_eq!(found, [("modal-group", 5)], "{control}");
    }
}

/// `M98 P9 M8` has the error of a call, and only that one.
#[test]
fn a_call_beside_another_m_code_is_reported_once() {
    for control in ["haas", "centroid"] {
        let found = issues(&after_head(control, "M98 P9100 M8"), Error);
        assert_eq!(found, [("subprogram", 5)], "{control}");
    }
}

#[test]
fn an_end_beside_a_stop_does_not_hide_what_comes_after_it() {
    for control in ONE {
        for line in ["M0 M30", "M30 M0", "M1 M2"] {
            let found = issues(&after_head(control, &format!("{line}\nG0 Z-1.")), Error);
            assert!(found.contains(&("one-m-code", 5)), "{control} {line}");
            assert!(
                found.contains(&("rapid-into-stock", 6)),
                "{control} {line}: {found:?}"
            );
        }
        // Beside a code that is no stop it still ends the program.
        let found = issues(&after_head(control, "M5 M30\nG0 Z-1."), Error);
        assert_eq!(found[0], ("one-m-code", 5), "{control}");
        assert!(!found.contains(&("rapid-into-stock", 6)), "{control}");
    }
}

#[test]
fn m19_beside_a_spindle_start_is_a_warning_where_no_fact_gives_the_order() {
    for control in ["fanuc", "mach3", "mazak"] {
        for line in ["M19 M3", "M3 M19", "M4 M19"] {
            let o = after_head(control, line);
            let found = issues(&o, Warning);
            assert!(
                found.contains(&("spindle-unsure", 5)),
                "{control} {line}: {found:?}"
            );
        }
        for line in ["M19\nM3", "M5 M19\nM3"] {
            let found = issues(&after_head(control, line), Warning);
            assert!(
                !found.contains(&("spindle-unsure", 5)),
                "{control} {line}: {found:?}"
            );
        }
    }
}

/// The number is not taken as `O2000`, so the call is an error, and the warning says what to write.
#[test]
fn a_call_to_a_number_after_a_colon_is_not_silent_on_fanuc() {
    let sub = |first: &str| format!("{first}\n{HEAD}M98 P1234\nM30\n");
    let o = run("fanuc", &sub(":1234"), None);
    assert_eq!(issues(&o, Error), [("subprogram", 6)]);
    let mut all = o.report.issues.iter();
    let told = all.any(|i| i.rule == "word-format" && i.text.contains("with an O"));
    assert!(told, "{:?}", o.report.issues);
}
