//! Words and modes that two codes may claim (#112): the P beside G54 and G64 on Centroid and beside
//! G59 on Mach, the motion that a G80 leaves, and a G0 in the block of a new cycle.
//! Provenance: our own hand-written programs; the control facts are named in `src/block_codes.rs` and
//! `src/offset_p.rs`.

use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Program, interpret};
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS1000 M3\nG0 X10. Y0. Z5.\n";
const DRILL: &str = "G99 G81 X0. Y0. Z-2. R1. F100.\n";

fn read(control: &str, body: &str) -> Program {
    let d = Dialect::by_name(control).unwrap();
    interpret(&format!("{HEAD}{body}\nM30\n"), &d, &Default::default())
}

fn found(p: &Program, severity: Severity) -> Vec<&'static str> {
    let of = p.issues.iter().filter(|i| i.severity == severity);
    of.map(|i| i.rule).collect()
}

fn errors(p: &Program) -> Vec<&'static str> {
    found(p, Severity::Error)
}

fn offset_warnings(p: &Program) -> usize {
    let all = found(p, Severity::Warning);
    all.iter().filter(|r| **r == "work-offset").count()
}

/// CNC12 mill manual p.254: G64 has a P of its own, 0 to 99.
#[test]
fn the_p_of_a_centroid_g64_is_not_a_wrong_work_offset() {
    for body in [
        "G54 G64 P20",
        "G17 G40 G80 G54 G64 P0",
        "G64 P5",
        "G54 G64",
        "G54 G64 P20 G3 X-10. Y0. I-10. J0. F100.",
    ] {
        let p = read("centroid", body);
        assert_eq!(errors(&p), [""; 0], "{body}");
        assert_eq!(offset_warnings(&p), 0, "{body}");
    }
    // 1 to 12 can be of either: said, and not reported as the offset G54 P5.
    let p = read("centroid", "G54 G64 P5");
    assert_eq!((errors(&p), offset_warnings(&p)), (vec![], 1));
    assert!(p.work_offsets.contains("G54") && !p.work_offsets.contains("G54 P5"));
    // G54.1 needs its P.
    assert_eq!(errors(&read("centroid", "G54.1 G64 P20")), ["work-offset"]);
}

/// CNC12 mill manual p.247: the P of G30 is the number of its reference point. That of G65 is the
/// number of its macro (p.255).
#[test]
fn the_p_of_a_centroid_g30_or_g65_is_not_taken_as_a_work_offset() {
    let p = read("centroid", "G54 G30 P2 Z20.");
    assert_eq!((errors(&p), offset_warnings(&p)), (vec![], 1));
    assert!(p.work_offsets.contains("G54") && !p.work_offsets.contains("G54 P2"));
    // No number of an offset.
    let p = read("centroid", "G54 G30 P13 Z20.");
    assert_eq!(errors(&p), ["work-offset"]);
    // A word before the G65 is an error of the call (#10).
    let p = read("centroid", "G54 G65 P9100");
    assert_eq!((errors(&p), offset_warnings(&p)), (vec!["subprogram"], 0));
}

/// G54.1 takes P1 to P500 (Tormach KB Programming 1100MX p.13), and an arc a P that counts its turns.
#[test]
fn a_pathpilot_g54_1_p_beside_an_arc_is_an_error() {
    let arc = "G3 X-10. Y0. Z-1. I-10. F100.";
    for body in [
        format!("G54.1 P3 {arc}"),
        format!("{arc} G54.1 P3"),
        "G3 F100.\nG54.1 P3 X-10. Y0. Z-1. I-10.".into(),
    ] {
        let body = format!("G54.1 P3\nG0 X10. Y0. Z5.\n{body}");
        assert_eq!(errors(&read("tormach", &body)), ["arc-turns"], "{body}");
    }
    // One turn, whichever code has the P; an offset in a block of its own; turns with no offset.
    let plain = read("tormach", arc);
    for (p, body) in [(1, format!("G54.1 P1 {arc}")), (3, arc.to_string())] {
        let body = format!("G54.1 P{p}\nG0 X10. Y0. Z5.\n{body}");
        let p = read("tormach", &body);
        assert_eq!(errors(&p), [""; 0], "{body}");
        assert_eq!(p.arcs[0].sweep, plain.arcs[0].sweep, "{body}");
    }
    assert_eq!(errors(&read("tormach", &format!("G54 {arc} P3"))), [""; 0]);
}

/// G81 has no P (p.263), so the P is of G54, which has 1 to 12 (p.253).
#[test]
fn a_wrong_g54_p_under_a_centroid_cycle_is_an_error() {
    for body in ["G54 P13 X5. Y5.", "G54 P13 G81 X5. Y5."] {
        let p = read("centroid", &format!("{DRILL}{body}"));
        assert_eq!(errors(&p), ["work-offset"], "{body}");
    }
    let p = read("centroid", &format!("{DRILL}G54 P12 X5. Y5."));
    assert_eq!((errors(&p), offset_warnings(&p)), (vec![], 0));
    assert!(p.work_offsets.contains("G54 P12"));
    // Beside the G81 itself it may be meant as a dwell.
    let p = read("centroid", "G54 P3 G99 G81 X0. Y0. Z-2. R1. F100.");
    assert_eq!((errors(&p), offset_warnings(&p)), (vec![], 1));
    // G82 has a dwell P (p.265).
    let dwell = "G99 G82 X0. Y0. Z-2. R1. P0.5 F100.\n";
    let p = read("centroid", &format!("{dwell}G54 P2 X5. Y5."));
    assert_eq!((errors(&p), offset_warnings(&p)), (vec![], 1));
}

/// Haas 96-8210 p.357, FANUC D74F-0210-PB11/02.1 p.104 and Mach4 p.11: G1 stays until another code
/// of its group, and G80 is of another one.
#[test]
fn g80_with_no_cycle_in_force_leaves_the_motion() {
    for control in ["fanuc", "haas", "centroid", "mazak", "mach4"] {
        let p = read(control, "G1 X9. F100.\nG17 G40 G80 G90\nX12.");
        let plain = read(control, "G1 X9. F100.\nG17 G40 G90\nX12.");
        assert_eq!(errors(&p), [""; 0], "{control}");
        assert_eq!(p.moves, plain.moves, "{control}");
        // After a G0 the cycle has ended, so the G80 cancels nothing.
        let p = read(control, &format!("{DRILL}G0 X8.\nG80\nX12."));
        assert_eq!(errors(&p), [""; 0], "{control}");
    }
    // After a cycle no fact names the motion, but on Centroid.
    for control in ["fanuc", "haas", "mazak", "mach4"] {
        let p = read(control, &format!("{DRILL}G80\nG80\nX12."));
        assert_eq!(errors(&p), ["no-motion-mode"], "{control}");
    }
    // Here G80 is of the group of G0 to G3.
    for control in ["linuxcnc", "tormach", "mach3"] {
        let p = read(control, "G1 X9. F100.\nG80\nX12.");
        assert_eq!(errors(&p), ["no-motion-mode"], "{control}");
    }
}

/// G50.1 names its axes with zeros; a Z there is no move of the G0 before the block.
#[test]
fn the_axes_of_a_mirror_cancel_beside_g80_are_no_move() {
    let p = read("fanuc", "G51.1 X0.\nG0 X5. Y5.\nG80 G50.1 X0. Y0. Z0.");
    let without = read("fanuc", "G51.1 X0.\nG0 X5. Y5.\nG50.1 X0. Y0. Z0.");
    assert_eq!(errors(&p), errors(&without));
}

/// A G0 ends the cycle in force, in its own block or in that of the next cycle.
#[test]
fn a_g0_beside_a_cycle_code_ends_the_old_cycle() {
    for control in ["fanuc", "haas", "centroid"] {
        for body in ["G0\nG81 X5. Y5.", "G0 G81 X5. Y5.", "G81 G0\nG81 X5. Y5."] {
            let p = read(control, &format!("{DRILL}{body}"));
            // The pair in one block is an error of its own (`cycle_block.rs`, `modal_groups.rs`).
            let expected: &[_] = match body {
                "G0 G81 X5. Y5." => &["modal-group"],
                "G81 G0\nG81 X5. Y5." => &["modal-group", "cycle"],
                _ => &["cycle"],
            };
            assert_eq!(errors(&p), expected, "{control} {body}");
            assert!(p.moves.iter().all(|m| m.to[1] != 5.0), "{control} {body}");
        }
        let p = read(control, &format!("{DRILL}G81 X5. Y5."));
        assert_eq!(errors(&p), [""; 0], "{control}");
    }
}

/// Mach3 p.128 and Mach4 p.45: the P is the number of the offset.
#[test]
fn the_p_of_a_mach_work_offset_is_no_count_of_turns() {
    let arc = "G3 X-1. Y1. I-1. J0. F100.";
    let plain = read("mach3", &format!("G91.1\nG0 X0. Y0.\n{arc}"));
    for (control, offset) in [
        ("mach3", "G59 P7"),
        ("mach4", "G59 P7"),
        ("mach4", "G54.1 P7"),
    ] {
        let start = format!("G91.1\n{offset}\nG0 X0. Y0.");
        let p = read(control, &format!("{start}\n{offset} {arc}"));
        assert_eq!(errors(&p), [""; 0], "{control} {offset}");
        assert_eq!(p.arcs, plain.arcs, "{control} {offset}");
        // An arc in G91 has a known shape from a place of any offset.
        let p = read(control, &format!("G91.1\nG0 X0. Y0.\n{offset}.5 G91 {arc}"));
        assert_eq!(errors(&p), ["work-offset"], "{control} {offset}");
    }
    // A P with no such code is still not explained.
    let p = read("mach3", &format!("G91.1\nG0 X0. Y0.\n{arc} P7"));
    assert_eq!(errors(&p), ["arc-turns"]);
}
