//! The tool length offset over several programs on one bar (#208): one that cuts with none, beside one
//! that takes one. The severities are those of one file (`length_unsure.rs`). The programs are made up
//! for the tests.

mod common;

use common::bar::{TOOLS, setup};
use gcode_sim::issue::Severity::{self, Error, Warning};
use gcode_sim::rotary::{Bar, Indexed, run_indexed_after};
use gcode_sim::tools;

/// The controls that read a bar and have G43.
const CONTROLS: [&str; 8] = [
    "haas", "linuxcnc", "tormach", "fanuc", "centroid", "mach3", "mach4", "grblhal",
];

/// The line of the cut in each program.
const CUT: usize = 7;

/// A program that cuts a slot 2 mm deep with `tool`, after `length` in a line of its own.
fn program(tool: u32, length: &str) -> String {
    format!(
        "G21 G90 G17 G54 G94\nT{tool} M6\nS5000 M3\n{length}\nG0 X10. Y0. Z30.\nG0 A0.\n\
         G1 Z8. F300.\nG1 X-30.\nG0 Z40.\nM30\n"
    )
}

fn run(control: &str, programs: &[&str]) -> Indexed {
    let mut cfg = common::config(control);
    cfg.tools = tools::parse_table(TOOLS).unwrap();
    let mut all: Vec<(String, String)> = (programs.iter().enumerate())
        .map(|(k, text)| (format!("p{}.nc", k + 1), text.to_string()))
        .collect();
    let (name, last) = all.pop().unwrap();
    let given = setup(Bar::Square(20.0));
    run_indexed_after(&all, (&last, &name), None, &cfg, &[], &given).unwrap()
}

/// The severity, line and text of each finding of the length offset.
fn found(o: &Indexed) -> Vec<(Severity, usize, &str)> {
    let all = o.report.issues.iter();
    let all = all.filter(|i| i.rule == "length-cancelled");
    all.map(|i| (i.severity, i.line, &*i.text)).collect()
}

#[test]
fn a_program_with_no_offset_after_one_that_takes_one() {
    for control in CONTROLS {
        for tool in [1, 2] {
            let o = run(control, &[&program(1, "G43 H1"), &program(tool, "")]);
            let all = found(&o);
            assert_eq!(all.len(), 1, "{control} T{tool}: {:?}", o.report.issues);
            // No fact settles what M30 does to the offset, so this is a warning on each control.
            assert_eq!((all[0].0, all[0].1), (Warning, CUT), "{control} T{tool}");
            assert!(all[0].2.contains("line 4 of p1.nc"), "{}", all[0].2);
            assert!(all[0].2.contains("not sure"), "{}", all[0].2);
            assert_eq!(o.report.bar.as_ref().unwrap().before[0].warnings, 0);
        }
    }
}

#[test]
fn a_program_with_no_offset_before_one_that_takes_one() {
    for control in CONTROLS {
        for tool in [1, 2] {
            let o = run(control, &[&program(tool, ""), &program(1, "G43 H1")]);
            let all = found(&o);
            assert_eq!(all.len(), 1, "{control} T{tool}: {:?}", o.report.issues);
            assert_eq!((all[0].0, all[0].1), (Warning, CUT), "{control} T{tool}");
            assert!(all[0].2.contains("line 4 of p2.nc takes one with G43"));
            assert!(all[0].2.ends_with("(in p1.nc)"), "{}", all[0].2);
            assert!(o.report.bar.as_ref().unwrap().before[0].warnings > 0);
        }
    }
}

#[test]
fn a_bar_with_no_offset_and_one_with_all_offsets_are_silent() {
    for control in CONTROLS {
        for tool in [1, 2] {
            let none = [&*program(1, ""), &program(tool, "")];
            assert_eq!(found(&run(control, &none)), [], "{control} T{tool}");
            // A G49 with no offset on the bar takes none.
            let off = [&*program(1, "G49"), &program(tool, "G49")];
            assert_eq!(found(&run(control, &off)), [], "{control} T{tool}");
            let own = program(tool, &format!("G43 H{tool}"));
            let all = [&*program(1, "G43 H1"), &own];
            assert_eq!(found(&run(control, &all)), [], "{control} T{tool}");
        }
    }
}

/// The work offsets have their own error, and the length offset is told beside it.
#[test]
fn one_work_offset_and_two() {
    for control in ["haas", "linuxcnc"] {
        for (first, last) in [("G43 H1", ""), ("", "G43 H1")] {
            for (offset, errors) in [("G54", 0), ("G55", 1)] {
                let last = program(2, last).replace("G54", offset);
                let o = run(control, &[&program(1, first), &last]);
                assert_eq!(found(&o).len(), 1, "{control} {offset}");
                let two = o
                    .report
                    .issues
                    .iter()
                    .filter(|i| i.rule == "a-work-offsets");
                assert_eq!(two.count(), errors, "{control} {offset}");
            }
        }
    }
}

/// A G49 is not undone by the end of a program, so it is judged as in one file.
#[test]
fn an_offset_that_was_cancelled_is_as_in_one_file() {
    let taken = program(1, "G43 H1");
    let cancelled = taken.replace("M30", "G49\nM30");
    for control in CONTROLS {
        for (tool, want) in [(1, Error), (2, Warning)] {
            for (first, last) in [(&cancelled, ""), (&taken, "G49")] {
                let o = run(control, &[first, &program(tool, last)]);
                let all: Vec<_> = found(&o).iter().map(|f| (f.0, f.1)).collect();
                // G49 with T2 in the spindle cancels the offset with that tool.
                let want = if last.is_empty() { want } else { Error };
                assert_eq!(all, [(want, CUT)], "{control} T{tool} {last}");
            }
        }
    }
}

/// LinuxCNC: a file between two `%` with no M30 leaves the modes on (2.9.7 p.927), so the offset is
/// that of T1, and M6 does not change it (p.979).
#[test]
fn a_linuxcnc_program_with_no_m30_leaves_its_offset_on() {
    let first = format!("%\n{}%\n", program(1, "G43 H1").replace("M30\n", ""));
    let of = |control: &str, tool| {
        let o = run(control, &[&first, &program(tool, "")]);
        found(&o).iter().map(|f| (f.0, f.1)).collect::<Vec<_>>()
    };
    assert_eq!(of("linuxcnc", 2), [(Error, CUT)]);
    assert_eq!(of("linuxcnc", 1), []);
    assert_eq!(of("tormach", 2), [(Warning, CUT)]);
}

#[test]
fn the_offset_goes_past_a_program_in_between() {
    let (taken, bare) = (program(1, "G43 H1"), program(2, ""));
    let still = "G21 G90 G17 G54\nG0 Z40.\nM30\n";
    let o = run("haas", &[&taken, still, &bare]);
    assert!(found(&o)[0].2.contains("line 4 of p1.nc"));
    let o = run("haas", &[&bare, still, &taken]);
    assert!(found(&o)[0].2.contains("line 4 of p3.nc"));
    // Each program that cuts with none is told.
    let o = run("haas", &[&bare, &taken, &bare, &bare]);
    assert_eq!(found(&o).len(), 3);
}

/// A tool with no G43 is not read as set by hand when another program takes an offset.
#[test]
fn a_turn_in_a_program_with_no_offset_is_not_judged() {
    let turns = program(1, "").replace("G0 Z40.\n", "G0 Z40.\nG0 A90.\nG0 A0.\n");
    let not_judged = |programs: &[&str]| {
        let o = run("linuxcnc", programs);
        o.report.bar.as_ref().unwrap().turns_not_judged
    };
    assert_eq!(not_judged(&[&turns, &program(1, "")]), 0);
    assert_eq!(not_judged(&[&turns, &program(1, "G43 H1")]), 3);
    assert_eq!(not_judged(&[&program(1, "G43 H1"), &turns]), 3);
}
