//! What stops the spindle beside M0, M1 and M6: another cycle after FANUC rigid tapping, two S words
//! in a block, M19, M60, Haas M89 and Centroid G76; and one cause does not hide another (#105, #106,
//! #107). Provenance: our own hand-written programs; the rules are ncfacts claims (pages in
//! `src/spindle.rs` and `src/threads.rs`).

mod common;

use common::run;

const OFF: &str = "cut-spindle-off";
const UNSURE: &str = "spindle-unsure";
const TWICE: &str = "word-twice";

/// A program: T1 M6 on line 2, `start` as line 3, a cut on line 5, then `between` from line 6 and
/// the cut `G1 X30.` after it.
fn program(start: &str, between: &str) -> String {
    format!(
        "G21 G90 G17 G94\nT1 M6\n{start}\nG0 X-30. Y0. Z-1.\nG1 X0. F300.\n{between}\nG1 X30.\nG0 Z5.\nM30\n"
    )
}

/// The findings about the spindle: rule and line.
fn found(control: &str, program: &str) -> Vec<(&'static str, usize)> {
    let o = run(control, program, None);
    let all = o.report.issues.iter().map(|i| (i.rule, i.line));
    all.filter(|(rule, _)| [OFF, UNSURE, TWICE].contains(rule))
        .collect()
}

#[test]
fn another_cycle_ends_fanuc_rigid_tapping() {
    let p = |cycle: &str, s: &str| {
        format!(
            "G21 G90 G17 G94\nT1 M6\nG0 X10. Y10. Z5.\nM29 S500\nG84 Z-1. R2. F500.\n{cycle} Z-1. R2. F100.\nG80\n{s} M3\nG1 X12. Z-2. F90.\nG0 Z5.\nM30\n"
        )
    };
    for cycle in ["G81 X0.", "G82 X0.", "G83 X0. Q1.", "G73 X0. Q1."] {
        let off = found("fanuc", &p(cycle, ""));
        assert!(off.contains(&(OFF, 9)), "{cycle}: {off:?}");
        let new = found("fanuc", &p(cycle, "S900"));
        assert!(!new.contains(&(OFF, 9)), "{cycle}: {new:?}");
    }
    // The second hole of the same G84 goes on with the S of the first.
    let more = p("X0.", "S900");
    assert_eq!(found("fanuc", &more), []);
}

#[test]
fn two_s_words_in_a_block_are_an_error_and_the_last_counts() {
    for c in [
        "linuxcnc", "tormach", "haas", "fanuc", "centroid", "mach3", "mach4", "mazak",
    ] {
        assert_eq!(
            found(c, &program("S900 S0 M3", "")),
            [(TWICE, 3), (OFF, 5), (OFF, 7)],
            "{c}"
        );
        // The other way round the spindle may turn, or the control gives an alarm.
        assert_eq!(found(c, &program("S0 S900 M3", "")), [(TWICE, 3)], "{c}");
    }
}

#[test]
fn one_doubt_does_not_hide_another() {
    // FANUC: M0, a cut, then a tool change and a cut in fresh metal.
    let p = program("S900 M3", "M0\nG1 X10.\nT5 M6\nG0 Z-1.");
    assert_eq!(found("fanuc", &p), [(UNSURE, 7), (UNSURE, 10)]);
    // A second M0 is a new stop.
    let p = program("S900 M3", "M0\nG1 X10.\nM0");
    assert_eq!(found("fanuc", &p), [(UNSURE, 7), (UNSURE, 9)]);
    // No S and a stop: two warnings, on the cut after both.
    let p = program("M3\nM0", "");
    assert_eq!(found("linuxcnc", &p), [(UNSURE, 6), (UNSURE, 6)]);
    // LinuxCNC's M6 is sure, also after an M0 that is not.
    let p = program("S900 M3", "M0\nT5 M6\nG0 Z-1.");
    assert_eq!(found("linuxcnc", &p), [(OFF, 9)]);
}

#[test]
fn m60_is_a_program_stop_on_linuxcnc_and_pathpilot() {
    for c in ["linuxcnc", "tormach"] {
        assert_eq!(found(c, &program("S900 M3", "M60")), [(UNSURE, 7)], "{c}");
        assert_eq!(found(c, &program("S900 M3", "M60\nM3")), [], "{c}");
    }
}

#[test]
fn a_cut_after_m19() {
    for c in ["linuxcnc", "tormach", "haas"] {
        assert_eq!(found(c, &program("S900 M3", "M19")), [(OFF, 7)], "{c}");
    }
    for c in ["fanuc", "centroid", "mach3", "mach4", "mazak"] {
        assert_eq!(found(c, &program("S900 M3", "M19")), [(UNSURE, 7)], "{c}");
    }
    for c in ["linuxcnc", "haas", "fanuc", "centroid"] {
        assert_eq!(found(c, &program("S900 M3", "M19\nM3")), [], "{c}");
    }
}

#[test]
fn haas_m89_stops_the_spindle_and_m88_starts_it_again() {
    assert_eq!(found("haas", &program("S900 M3", "M89")), [(OFF, 7)]);
    assert_eq!(found("haas", &program("S900 M3", "M89\nM3")), []);
    assert_eq!(found("haas", &program("S900 M3", "M88")), []);
    // It comes after the move of its block.
    assert_eq!(found("haas", &program("S900 M3", "G1 X10. M89\nM3")), []);
}

#[test]
fn haas_starts_the_spindle_after_the_move_of_the_block() {
    // Line 7 cuts before its M3; the cut of line 8 is right.
    for stop in ["M5", "M0", "M89"] {
        let p = program("S900 M3", &format!("{stop}\nG1 X10. M3"));
        assert_eq!(found("haas", &p), [(OFF, 7)], "{stop}");
        // On LinuxCNC M3 comes before the move (p.927).
        assert_eq!(found("linuxcnc", &p), [], "{stop}");
    }
    // A spindle that turns already turns on, and a move in air is no cut.
    assert_eq!(found("haas", &program("S900 M3", "G1 X10. M3")), []);
    assert_eq!(found("haas", &program("G0 X-30. Z5. S900 M3", "")), []);
}

#[test]
fn centroid_g76_ends_with_m5() {
    let p = |after: &str| {
        format!(
            "G21 G90 G17 G94\nT1 M6\nS900 M3\nG0 X0. Y0. Z5.\nG76 X0. Y0. Z-1. R2. Q0.1 F100.\nG80\n{after}\nG1 X10. Z-1. F90.\nG0 Z5.\nM30\n"
        )
    };
    assert_eq!(found("centroid", &p("")), [(OFF, 8)]);
    assert_eq!(found("centroid", &p("M3")), []);
    // No fact says if a second hole starts the spindle again.
    let two = p("M3").replace("G80", "X10.\nG80");
    assert_eq!(found("centroid", &two), [(UNSURE, 6)]);
}
