//! Words that no motion of their block uses, or that another code of it takes (#101, #108, #109,
//! #110): work offsets, tool numbers, G93 without F, M61, arcs with R, and axis words beside G5.1,
//! G43.1 and G50.1.
//! Provenance: our own programs, with results known by hand; the rules are those of `data/ncfacts`,
//! with their pages in `src/offsets.rs`, `src/inverse_time.rs` and `src/own_words.rs`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "centroid", "haas"];
const FAMILY: [&str; 2] = ["linuxcnc", "tormach"];
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X10. Y5. Z5.\n";
/// In the stock at X0 Y0 Z-1.
const DOWN: &str = "G0 X0. Y0.\nG1 Z-1. F100.\n";

fn go(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG0 Z5.\nM30\n"), None)
}

fn found(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    // The head and the lines plunge with a flat end mill, which is not what is tested here.
    let all = all.filter(|i| i.severity == severity && i.rule != "feed-plunge");
    all.map(|i| (i.rule, i.line)).collect()
}

/// The lines (the first is line 5) give one error, of this rule, on their last line.
fn refused(controls: &[&str], rule: &'static str, lines: &str) {
    for control in controls {
        let o = go(control, lines);
        let want = (rule, 4 + lines.lines().count());
        assert_eq!(found(&o, Severity::Error), [want], "{control}: {lines}");
        assert!(!o.report.pass, "{control}: {lines}");
    }
}

/// The lines give no error and no warning.
fn clean(controls: &[&str], lines: &str) {
    for control in controls {
        let o = go(control, lines);
        for severity in [Severity::Error, Severity::Warning] {
            assert_eq!(found(&o, severity), [], "{control}: {lines}");
        }
    }
}

/// The lines give no error, and one warning, of this rule, on their last line.
fn warned(controls: &[&str], rule: &'static str, lines: &str) {
    for control in controls {
        let o = go(control, lines);
        let want = (rule, 4 + lines.lines().count());
        assert_eq!(found(&o, Severity::Error), [], "{control}: {lines}");
        assert_eq!(found(&o, Severity::Warning), [want], "{control}: {lines}");
    }
}

#[test]
fn a_work_offset_that_the_control_does_not_have_is_an_error() {
    let rule = "work-offset";
    refused(&FIVE, rule, "G54.9");
    refused(&FIVE, rule, "G54.1");
    refused(&["linuxcnc", "centroid", "haas"], rule, "G54.1 P1");
    refused(&["fanuc", "centroid", "haas"], rule, "G59.1");
    for p in ["P0", "P501", "P1.5", "P3.00000000000000001", "P-1"] {
        refused(&["tormach"], rule, &format!("G54.1 {p}"));
    }
    refused(&["fanuc"], rule, "G54.1 P301");
    for p in ["P0", "P13", "P1.5"] {
        refused(&["centroid"], rule, &format!("G54 {p}"));
    }
}

#[test]
fn a_work_offset_that_the_control_has_is_clean() {
    for g in ["G54", "G55", "G56", "G57", "G58", "G59"] {
        clean(&FIVE, g);
    }
    for g in ["G59.1", "G59.2", "G59.3"] {
        clean(&FAMILY, g);
    }
    clean(&["tormach"], "G54.1 P1\nG54.1 P500");
    clean(&["fanuc"], "G54.1 P1\nG54.1 P48");
    clean(&["centroid"], "G54 P1\nG54 P12");
    // The P of a dwell is not that of the G54.
    clean(&["centroid", "fanuc"], "G54 G4 P100");
    // An option decides over 48 (D74F-0210 p.106); no fact names a G54 with a P.
    warned(&["fanuc"], "work-offset", "G54.1 P49");
    warned(&["fanuc"], "work-offset", "G54 P3");
}

#[test]
fn a_feed_move_with_no_f_in_g93_is_not_silent() {
    let needs = ["linuxcnc", "tormach", "haas"];
    let open = ["fanuc", "centroid"];
    for lines in [
        "G93 G1 Z-1. F60.\nX5.",
        "G93 G1 Z-1.",
        "G93 G1 Z-1. F60.\nG2 X14. Y5. R5.",
    ] {
        refused(&needs, "inverse-time", lines);
        warned(&open, "inverse-time", lines);
    }
    // The F of G94 is not that of G93.
    refused(&needs, "inverse-time", "G1 Z-1. F60.\nG93 X5.");
    refused(&needs, "inverse-time", "G93 G53 G1 Z0.");
    warned(&["fanuc"], "inverse-time", "G93 G53 G1 Z0.");
    for fine in [
        "G93 G1 Z-1. F60.\nX5. F60.\nG0 Z5.\nX9.",
        "G93 G1 Z-1. F60.\nG94 X5. F100.\nX6.",
        "G93 G53 G1 Z0. F60.",
        "G93 G53 G0 Z0.",
    ] {
        clean(&FIVE, fine);
    }
    // G53 is a rapid on Centroid (p.252).
    clean(&["centroid"], "G93 G53 G1 Z0.");
}

#[test]
fn a_canned_cycle_in_g93() {
    let hole = "G93 G98 G81 X5. Y5. Z-2. R1. F60.";
    refused(&FAMILY, "inverse-time", hole);
    clean(&["fanuc", "centroid", "haas"], hole);
    refused(&["haas"], "inverse-time", &format!("{hole}\nX15."));
}

#[test]
fn a_tool_number_that_is_not_whole_from_zero_up_names_no_tool() {
    for control in FIVE {
        for t in ["T1.9", "T-1", "T1.00000000000000001", "T99999999999"] {
            let lines = format!("{t} M6\nM3 S1000\n{DOWN}");
            let errors = found(&go(control, &lines), Severity::Error);
            assert!(errors.contains(&("tool-word", 5)), "{control} {t}");
            // The old tool does not cut on.
            assert!(errors.len() > 1, "{control} {t}: {errors:?}");
        }
        clean(&[control], "T1\nM6\nM3 S1000\nG0 X10. Y5. Z5.");
        clean(&[control], "T05 M6\nM3 S1000\nG0 X10. Y5. Z5.");
    }
    // Grbl refuses T-1 itself; a first T1.9 was taken as T1 there.
    let o = run("grbl", "G21 G90 G17\nT1.9\nM3 S1000\nG0 X0 Y0 Z5\n", None);
    assert!(found(&o, Severity::Error).contains(&("tool-word", 2)));
}

#[test]
fn m61_needs_a_whole_q() {
    for m in ["M61", "M61 Q-1", "M61 Q1.5"] {
        let lines = format!("{DOWN}G0 Z5.\n{m}");
        for control in FAMILY {
            let errors = found(&go(control, &lines), Severity::Error);
            assert!(errors.contains(&("tool-word", 8)), "{control} {m}");
        }
    }
    clean(&FAMILY, "M61 Q5");
    clean(&["centroid", "haas"], "M61");
}

#[test]
fn an_arc_with_r_and_another_centre_is_an_error() {
    for arc in [
        "G2 X4. Y0. I-2. R2.",
        "G2 X4. Y0. I2. R3.",
        "G2 X4. Y0. I2. J1. R2.",
        "G3 X4. Y4. I4. R4.",
    ] {
        refused(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
    // Both give the same arc: the minor one, the major one, and with rounded words.
    for arc in [
        "G2 X4. Y0. I2. R2.",
        "G2 X4. Y4. I4. J0. R4.",
        "G2 X4. Y4. I0. J4. R-4.",
        "G3 X6. Y2. I2.293 J3.122 R3.874",
    ] {
        warned(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
    clean(&FIVE, &format!("{DOWN}G2 X4. Y0. R2."));
    clean(&FIVE, &format!("{DOWN}G2 X4. Y0. I2."));
    // The end is almost the start: the centre gives a full circle, the R a very short arc.
    for arc in ["G2 X0.001 I8. R8.", "G3 X0.001 Y0. I8. J0. R8."] {
        refused(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
    // A centre word that is not of the plane of the arc.
    for arc in ["G2 X4. Y0. R2. K5.", "G18 G2 X4. Z-1. R2. J5."] {
        refused(&FIVE, "arc", &format!("{DOWN}{arc}"));
    }
}

/// The scaling changes the gap between the two arcs, so they are not compared (one word is enough).
#[test]
fn an_arc_with_r_and_a_centre_under_a_scaling_is_an_error() {
    for (control, scaling) in [
        ("haas", "G51 X0. Y0. Z0. P0.5"),
        ("haas", "G51 X0. Y0. Z0. P500."),
        ("fanuc", "G51 X0. Y0. Z0. P2."),
        ("centroid", "G51 X0. Y0. I2. J2."),
    ] {
        let start = format!("{scaling}\nG0 X0. Y0. Z0.01\nG1 Z-0.002 F100.");
        // The two differ by 0.01 mm at most before the scaling.
        for arc in ["G2 X0.01 I0.005 J-0.01 R0.005", "G2 X0.01 I0.005 R0.005"] {
            refused(&[control], "arc", &format!("{start}\n{arc}"));
        }
        for arc in ["G2 X0.01 I0.005", "G2 X0.01 R0.005"] {
            let o = go(control, &format!("{start}\n{arc}"));
            assert_eq!(found(&o, Severity::Error), [], "{control}: {arc}");
        }
        // The factor 1 again.
        if control == "haas" {
            warned(&["haas"], "arc", &format!("{DOWN}G2 X4. Y0. I2. R2."));
        }
    }
}

#[test]
fn r_or_a_centre_on_a_straight_move_is_an_error() {
    for line in ["G1 X10. R5.", "G1 X10. I5. J0.", "G0 Z5. R1.", "X10. K1."] {
        refused(&FIVE, "not-simulated", &format!("{DOWN}{line}"));
    }
    // On a move to a machine position too.
    for line in [
        "G53 G0 Z0. R5.",
        "G53 G1 Z0. I5. J2. F100.",
        "G91 G28 Z0. R5.",
        "G91 G30 Z0. K1.",
    ] {
        for control in FIVE {
            let o = go(control, &format!("{DOWN}{line}\nG90 G0 X0. Y0."));
            let errors = found(&o, Severity::Error);
            assert_eq!(errors, [("not-simulated", 7)], "{control}: {line}");
        }
    }
    // The comma of a corner word is not read (FANUC D74F-0210 p.131, Haas 96-8210 p.357).
    let corner = format!("{DOWN}G1 X10. ,R5.");
    refused(&["fanuc", "haas"], "not-simulated", &corner);
    // The R of M19 is an angle (LinuxCNC p.980, Haas p.473).
    let angle = format!("{DOWN}G0 Z5. M19 R90. Q2.");
    clean(&["linuxcnc", "tormach", "haas"], &angle);
    // No fact gives M19 an R on these.
    let angle = format!("{DOWN}G1 X10. M19 R5.");
    refused(&["fanuc", "centroid"], "not-simulated", &angle);
    let mach = format!("{DOWN}G1 X14 R5");
    refused(&["mach3", "mach4"], "not-simulated", &mach);
    // A move under G41 with a centre word has one error, not two.
    let comp = "G1 Z-1. F100.\nG41 D1 X20. I1.";
    refused(&["linuxcnc"], "cutter-comp", comp);
}

#[test]
fn an_r_arc_with_no_end_is_an_error() {
    for line in [
        "G2 R5. P2",
        "G2 R5.",
        "G3 P2",
        "G2 X10. Y0. R5.\nR5.",
        "G2 X10. Y0. R5.\nG54 R5.",
    ] {
        refused(&FIVE, "arc", &format!("{DOWN}{line}"));
    }
    let arc = format!("{DOWN}G2 X10. Y0. R5.");
    for other in ["G4 P1", "M8", "G55", "F200."] {
        clean(&FIVE, &format!("{arc}\n{other}"));
    }
    clean(&FIVE, &format!("{DOWN}G2\nX10. Y0. R5."));
    clean(&["fanuc"], &format!("{arc}\nG5.1 Q1 R5."));
    refused(&["fanuc", "centroid"], "arc", &format!("{DOWN}G2 R5. M19"));
    // An M code hides the P only where it takes one.
    let with = |m: &str| format!("{DOWN}G2 P2 {m}");
    refused(&["linuxcnc", "fanuc", "centroid"], "arc", &with("M8"));
    refused(&FIVE, "arc", &with("M9"));
    clean(&["haas", "tormach"], &with("M8"));
    clean(&["linuxcnc"], &with("M64"));
    // So does a G code: the P of G54 is an offset on Centroid only (p.253).
    for g in ["G54", "G55", "G17"] {
        let block = format!("{DOWN}{g} G2 P2");
        refused(&["linuxcnc", "tormach", "haas"], "arc", &block);
    }
    clean(&["centroid"], &format!("{DOWN}G54 G2 P2"));
    let o = go("fanuc", &format!("{DOWN}G54 G2 P2"));
    assert_eq!(found(&o, Severity::Error), [("arc", 7)]);
    clean(&["linuxcnc", "tormach"], &format!("{DOWN}G64 G2 P2"));
    refused(&["linuxcnc", "tormach"], "arc", &format!("{DOWN}G61 G2 P2"));
}

/// The axis words move nothing: no cut to X0 Y0, and no hole under a kept cycle.
#[test]
fn axis_words_beside_a_code_that_moves_nothing() {
    let old = ["fanuc", "centroid", "haas"];
    let no_mirror = ["linuxcnc", "tormach", "centroid", "haas"];
    for (controls, code) in [
        (&old[..], "G5.1 X0. Y0."),
        (&old[..], "G43.1 X0. Y0."),
        (&no_mirror[..], "G50.1 X0. Y0."),
    ] {
        for control in controls {
            let o = go(control, &format!("G1 Z-1. F100.\nX15.\n{code}"));
            let errors = found(&o, Severity::Error);
            assert!(errors.contains(&("not-simulated", 7)), "{control} {code}");
            assert_eq!(h(&o.dexel, 0.0, 0.0), 0.0, "{control} {code}");
        }
    }
    for control in no_mirror {
        let o = go(control, "G98 G81 X5. Y5. Z-2. R1. F100.\nG50.1 X15.");
        let errors = found(&o, Severity::Error);
        assert!(errors.contains(&("not-simulated", 6)), "{control}");
        assert_eq!(h(&o.dexel, 15.0, 5.0), 0.0, "{control}");
    }
    clean(&["fanuc", "haas"], "G5.1 Q1");
    clean(&FIVE, "G50.1");
}

#[test]
fn g43_1_on_linuxcnc_and_pathpilot_moves_nothing() {
    for control in FAMILY {
        let moves = |line: &str| go(control, line).report.run.moves;
        assert_eq!(moves("G43.1 Z1."), moves("G49"), "{control}");
    }
    warned(&FAMILY, "length-offset", "G43.1 Z1.");
    refused(&FAMILY, "not-simulated", "G43.1 X1. Z1.");
    refused(&FAMILY, "not-simulated", "G0 G43.1 Z1.");
    refused(&FAMILY, "not-simulated", "G43.1 G33.1 Z-4. K1.");
    // A full circle needs no axis word; nothing of it is cut.
    let down = "G1 Z-1. F100.";
    for circle in ["G43.1 G2 I5. F100.", "G2 G43.1 J5. F100."] {
        refused(&FAMILY, "not-simulated", &format!("{down}\n{circle}"));
        refused(
            &["fanuc", "haas"],
            "not-simulated",
            &format!("{down}\n{circle}"),
        );
        for control in FAMILY {
            let moves = |line: &str| go(control, line).report.run.moves;
            assert_eq!(
                moves(&format!("{down}\n{circle}")),
                moves(down),
                "{control}"
            );
        }
    }
    refused(&FAMILY, "not-simulated", "G43.1 G33.1 K1.");
}

#[test]
fn the_same_gaps_on_mach3_and_mach4() {
    let both = ["mach3", "mach4"];
    refused(&both, "inverse-time", "G93 G53 G1 Z0");
    clean(&both, "G93 G53 G1 Z0 F60");
    refused(&both, "code-not-interpreted", "M61 Q5");
    refused(&both, "code-not-interpreted", "M72");
    for g in ["G8", "G61.1", "G103", "G187"] {
        warned(&both, "code-not-in-facts", g);
    }
    // Mach3 p.128: G53 needs G0 or G1.
    let after_arc = "G2 X14 Y5 R5 F100\nG53 Z0";
    refused(&["mach3"], "no-motion-mode", "G80\nG53 Z0");
    refused(&["mach3"], "no-motion-mode", after_arc);
    warned(&["mach4"], "no-motion-mode", after_arc);
    // On Mach4 the G0 before a G80 alone stays (`shared_words.rs`).
    clean(&["mach4"], "G80\nG53 Z0");
    clean(&both, "G53 Z0");
}
