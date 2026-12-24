//! The one-shot group of FANUC and Mach4 in full, the output pins of LinuxCNC and PathPilot (#100),
//! and a Haas cycle code on a line of its own before a row of holes in G91 (#103).
//! Provenance: our own programs, with results known by hand; the rules are those of
//! `src/modal_groups.rs` and `src/cycles.rs`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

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
fn every_code_of_the_one_shot_group_counts() {
    for (control, line) in [
        ("fanuc", "G05.1 Q1 G53 G0 Z0."),
        ("fanuc", "G53 G08 P1 G0 Z0."),
        ("fanuc", "G05.1 Q1 G08 P1"),
        ("fanuc", "G53 G92.1 G0 Z0."),
        ("mach4", "G53 G92.1 G0 Z0."),
    ] {
        let found = errors(&after_head(control, line));
        let clash = found.contains(&("modal-group", 5));
        assert!(clash, "{control} {line}: {found:?}");
    }
    // Alone, or beside a code of another group, they are good.
    for line in [
        "G05.1 Q1",
        "G08 P1",
        "G05.1 Q0\nG53 G0 Z0.",
        "G53 G0 G49 Z0.",
    ] {
        assert_eq!(errors(&after_head("fanuc", line)), [], "{line}");
    }
}

#[test]
fn two_output_codes_in_a_block_are_an_error() {
    for (control, line) in [
        ("linuxcnc", "M62 M63 P1"),
        ("linuxcnc", "M64 P0 M65"),
        ("linuxcnc", "M67 M68 E0 Q1."),
        ("linuxcnc", "M64 M64 P1"),
        ("tormach", "M64 P0 M65"),
    ] {
        let o = after_head(control, &format!("{line}\nG0 X5."));
        assert_eq!(errors(&o), [("modal-group", 5)], "{control} {line}");
    }
    for line in ["M62 P1", "M64 P1\nM65 P1", "M64 P1 M8"] {
        assert_eq!(errors(&after_head("linuxcnc", line)), [], "{line}");
    }
}

/// The Workbook (p.78) shows a row that goes on with the cycle before it, not one after a new code.
#[test]
fn a_haas_cycle_code_without_axes_ends_the_kept_levels() {
    let first = "G90 G99 G81 X0. Y0. Z-4. R1. F100.\n";
    for code in ["G83 Q1.", "G81", "G82 P1."] {
        for between in [format!("G91 {code}"), format!("{code}\nG91")] {
            let o = after_head("haas", &format!("{first}{between}\nX5.\nG90 G80"));
            let found = errors(&o);
            assert!(found.iter().any(|e| e.0 == "cycle"), "{between}: {found:?}");
            assert_eq!(h(&o.dexel, 5.05, 0.05), 0.0, "{between}");
        }
    }
    // The row itself, with other blocks between that change no cycle.
    for between in ["G91", "M8\nG91", "G91\nX0. L0"] {
        let o = after_head("haas", &format!("{first}{between}\nX5.\nX5.\nG90 G80"));
        assert_eq!(errors(&o), [], "{between}");
        for x in [5.05, 10.05] {
            assert_eq!(h(&o.dexel, x, 0.05), -4.0, "{between} {x}");
        }
    }
}
