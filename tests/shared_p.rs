//! What #104 left on main (516752b): one P for two codes with no G54.1, or with an M code, numbers of
//! an offset, of a reference point or of turns that are not whole, an R in a dwell with no cycle in
//! force, and an arc beside G28 on grblHAL. Provenance: our own programs, with results known by
//! hand; the rules are those of `data/ncfacts`, with the pages in `src/shared_p.rs`.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const ALL: [&str; 9] = [
    "linuxcnc", "tormach", "fanuc", "centroid", "haas", "mach3", "mach4", "mazak", "grblhal",
];
/// Six lines, so a case starts on line 7. The arcs start at X10. Y0.
const HEAD: &str = "G21 G90 G17 G40 G80 G94\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0.\nG43 Z5. H1 M8\n";
const ARC: &str = "X-10. Y0. I-10. J0. F100.";

fn of(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None)
}

fn found(control: &str, lines: &str, severity: Severity) -> Vec<(&'static str, usize)> {
    let o = of(control, lines);
    (o.report.issues.iter())
        .filter(|i| i.severity == severity)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn errors(control: &str, lines: &str) -> Vec<(&'static str, usize)> {
    found(control, lines, Severity::Error)
}

fn warned(control: &str, lines: &str, rule: &'static str) -> bool {
    let w = found(control, lines, Severity::Warning);
    w.contains(&(rule, 7))
}

#[test]
fn a_count_of_turns_that_is_not_whole_is_an_error() {
    // LinuxCNC p.933. Main cut two turns for P1.5.
    for control in ["linuxcnc", "tormach"] {
        for p in ["P1.5", "P2.00000000000000001", "P0", "P-1", "P0.6"] {
            let e = errors(control, &format!("G2 {ARC} {p}"));
            assert_eq!(e, [("arc-turns", 7)], "{control} {p}");
        }
        for p in ["", "P1", "P2", "P2."] {
            assert_eq!(errors(control, &format!("G2 {ARC} {p}")), [], "{p}");
        }
    }
}

#[test]
fn a_length_offset_number_that_is_not_whole_is_an_error() {
    // LinuxCNC p.952, PathPilot KB 1100MX p.12; our choice on the others.
    for control in ALL {
        for h in ["H1.5", "H-1", "H1.00000000000000001"] {
            let e = errors(control, &format!("G43 {h}"));
            assert_eq!(e, [("length-offset", 7)], "{control} {h}");
        }
        for h in ["H1", "H1.", "H0", "H01"] {
            let e = errors(control, &format!("G43 {h}"));
            assert!(e.iter().all(|e| e.0 != "length-offset"), "{control} {h}");
        }
    }
}

#[test]
fn a_reference_point_that_is_not_whole_or_not_known_is_an_error() {
    for control in ALL {
        for p in ["P2.5", "P2.00000000000000001", "P0", "P-2"] {
            let e = errors(control, &format!("G30 {p} Z6."));
            assert_eq!(e, [("machine-move", 7)], "{control} {p}");
        }
        for fine in ["G30 Z6.", "G30 P2 Z6.", "G30 P3 Z6."] {
            assert_eq!(errors(control, fine), [], "{control} {fine}");
        }
    }
    // FANUC D74F-0210-PB11/02.1 p.153 and Mach4 p.37 have P2 to P4; P1 is G28 on Centroid (p.247).
    for control in ["fanuc", "mach4"] {
        for p in ["P1", "P5"] {
            let e = errors(control, &format!("G30 {p} Z6."));
            assert_eq!(e, [("machine-move", 7)], "{control} {p}");
        }
    }
    assert_eq!(errors("centroid", "G30 P1 Z6."), []);
}

#[test]
fn a_mach4_work_offset_is_read_as_it_is_written() {
    // Its value is 2 as a floating-point number.
    for (control, line) in [
        ("mach4", "G54.1 P2.00000000000000001"),
        ("mach4", "G59 P7.00000000000000001"),
        ("mach3", "G59 P7.00000000000000001"),
    ] {
        assert_eq!(errors(control, line), [("work-offset", 7)], "{line}");
    }
    assert_eq!(errors("mach4", "G54.1 P2."), []);
}

#[test]
fn one_p_for_the_turns_of_an_arc_and_another_code_is_an_error() {
    for (control, code) in [
        ("linuxcnc", "G4"),
        ("tormach", "G4"),
        ("linuxcnc", "G64"),
        ("tormach", "G64"),
        ("linuxcnc", "M64"),
        ("tormach", "M64"),
    ] {
        let e = errors(control, &format!("{code} G2 {ARC} P2"));
        assert_eq!(e, [("arc-turns", 7)], "{control} {code}");
        // One turn, whichever code has the P.
        let e = errors(control, &format!("{code} G2 {ARC} P1"));
        assert_eq!(e, [], "{control} {code}");
    }
    // The coolant code takes no P that anybody writes on an arc.
    assert_eq!(errors("tormach", &format!("G2 {ARC} P2 M8")), []);
}

#[test]
fn one_p_for_a_work_offset_and_an_m_code_is_an_error() {
    for (control, line) in [
        ("tormach", "G54.1 M64 P2"),
        ("tormach", "G54.1 M66 P1 L0"),
        ("mach4", "G54.1 M62 P2"),
        ("mach4", "G59 M64 P7"),
        ("fanuc", "G54.1 G8 P1"),
        ("mach3", "G59 G4 P20"),
    ] {
        let o = of(control, line);
        let e = errors(control, line);
        assert_eq!(e, [("work-offset", 7)], "{control} {line}");
        let numbered = o.program.work_offsets.iter().any(|w| w.contains('P'));
        assert!(!numbered, "{control} {line}");
    }
    for (control, line) in [
        ("tormach", "G54.1 P2 M8"),
        ("tormach", "G54.1 P2 M66 E0 L0"),
        ("mach4", "G54.1 P2 M3"),
        ("mach3", "G59 P20"),
    ] {
        assert_eq!(errors(control, line), [], "{control} {line}");
        assert!(!warned(control, line, "shared-word"), "{control} {line}");
    }
    // A G64 alone is an ordinary block, so this is only a warning.
    assert_eq!(errors("tormach", "G54.1 P2 G64"), []);
    assert!(warned("tormach", "G54.1 P2 G64", "shared-word"));
}

#[test]
fn one_p_for_two_codes_that_change_no_cut_is_a_warning() {
    let hole = "G4 G82 X0. Y0. R1. Z-4. P1 F100.";
    for (control, line) in [
        ("linuxcnc", hole),
        ("tormach", hole),
        ("haas", hole),
        ("mach3", hole),
        ("grblhal", hole),
        ("linuxcnc", "G64 G4 P1"),
        ("centroid", "G64 G4 P20"),
        ("linuxcnc", "G4 M66 P1"),
        ("mach4", "G4 M62 P1"),
        ("grblhal", "G4 M62 P1"),
        ("haas", "G4 M19 P1"),
        ("haas", "G187 G82 X0. Y0. R1. Z-4. P1 F100."),
    ] {
        assert_eq!(errors(control, line), [], "{control} {line}");
        assert!(warned(control, line, "shared-word"), "{control} {line}");
    }
    // The P of the G82 in force is a dwell too.
    let kept = "G82 X0. Y0. R1. Z-4. P1 F100.\nG4 P2 X5.";
    let w = found("linuxcnc", kept, Severity::Warning);
    assert_eq!(w, [("shared-word", 8)]);
    // Ordinary blocks.
    for control in ALL {
        for line in [
            "G4 P2",
            "M9\nG4 P2",
            "G82 X0. Y0. R1. Z-4. P1 F100.\nX5.",
            "G82 X0. Y0. R1. Z-4. P1 F100.\nG4 P2",
        ] {
            let w = found(control, line, Severity::Warning);
            assert!(w.iter().all(|w| w.0 != "shared-word"), "{control} {line}");
        }
        if control != "mach4" {
            assert!(!warned(control, "G4 P2 M9", "shared-word"), "{control}");
        }
    }
    // The X is the time (FANUC), so the P is of the cycle.
    assert!(!warned("fanuc", "G4 X1. P2", "shared-word"));
}

#[test]
fn a_centroid_g54_beside_a_dwell_is_in_doubt() {
    // G54 P1 to P12 (p.253), a dwell (p.244), G82 (p.265).
    for line in ["G54 G4 P2", "G54 G82 X0. Y0. R1. Z-4. P2 F100."] {
        assert_eq!(errors("centroid", line), [], "{line}");
        assert!(warned("centroid", line, "work-offset"), "{line}");
    }
    for line in ["G54 G4 P0.5", "G54 G4 P20", "G54 P2"] {
        assert!(!warned("centroid", line, "work-offset"), "{line}");
    }
}

#[test]
fn an_r_in_a_dwell_that_nothing_takes_is_an_error() {
    for control in ALL {
        let e = errors(control, "G4 P100 R2.");
        assert_eq!(e, [("word-not-read", 7)], "{control}");
        assert_eq!(errors(control, "G4 P100"), [], "{control}");
    }
    // With a cycle in force too, where the X is the time (Mach4 p.17).
    let hole = "G81 X0. Y0. R1. Z-4. F100.";
    let e = errors("mach4", &format!("{hole}\nG4 X1. R2.\nX5."));
    assert_eq!(e, [("word-not-read", 8)]);
}

#[test]
fn an_arc_beside_a_way_home_is_an_error_on_grblhal() {
    for line in ["G28 G2 X0. Y0. R10. F100.", "G30 G3 X0. Y0. R10. F100."] {
        let e = errors("grblhal", line);
        assert_eq!(e, [("motion-codes", 7)], "{line}");
    }
    assert_eq!(errors("grblhal", "G28 Z6."), []);
    assert_eq!(errors("grblhal", "G2 X-10. Y0. R10. F100.\nG28 Z6."), []);
}
