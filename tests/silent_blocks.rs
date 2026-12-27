//! Blocks that passed with no message (#170 to #173): M codes that are not run, words that nothing
//! takes, modes that the program does not set, arcs that do not close, and odd text. And the ordinary
//! blocks like them, which stay free of findings. Each wrong one passed at 1f147a7.
//! Provenance: our own programs; the rules and their pages are in the modules named below.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity::{self, Error, Warning};

/// Lines 1 to 4. The stock is 40 x 40 x 10 mm with its top at Z0.
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X10. Y0. Z5.\n";
/// The controls with no closed list of M codes before #170.
const OPEN: [&str; 7] = [
    "fanuc", "haas", "centroid", "linuxcnc", "tormach", "mach3", "mach4",
];
const RS274: [&str; 3] = ["linuxcnc", "tormach", "mach3"];

fn found(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let issues = o.report.issues.iter().filter(|i| i.severity == severity);
    let told = issues.filter(|i| i.rule != "feed-plunge");
    told.map(|i| (i.rule, i.line)).collect()
}

/// The errors and the warnings of a program with these lines, the first of them line 5.
fn of(control: &str, lines: &str) -> [Vec<(&'static str, usize)>; 2] {
    let o = run(control, &format!("{HEAD}{lines}\nM30\n"), None);
    [found(&o, Error), found(&o, Warning)]
}

fn clean(control: &str, lines: &str) {
    assert_eq!(of(control, lines), [vec![], vec![]], "{control}: {lines}");
}

// #170: `src/m_codes.rs` and `src/lost_words.rs`.

#[test]
fn an_m_code_that_is_not_known_to_be_harmless_is_an_error() {
    for control in OPEN {
        for m in ["M96 P10 Q5", "M77.1", "M123", "M900"] {
            // Haas shows the screen again with M77, and Centroid writes a file with M123.
            if (control, m) == ("centroid", "M123") {
                continue;
            }
            let [errors, _] = of(control, m);
            assert_eq!(errors, [("code-not-interpreted", 5)], "{control}: {m}");
        }
    }
    for (control, codes) in [
        ("haas", &["M16", "M39", "M46", "M50", "M71", "M199"][..]),
        ("centroid", &["M39", "M105", "M125", "M297"]),
        ("linuxcnc", &["M100", "M199"]),
        ("tormach", &["M28", "M101"]),
    ] {
        for m in codes {
            let [errors, _] = of(control, m);
            assert_eq!(errors, [("code-not-interpreted", 5)], "{control}: {m}");
        }
    }
}

#[test]
fn an_m_code_with_a_source_that_moves_nothing_has_no_finding() {
    for control in OPEN {
        for m in ["M7", "M8", "M9"] {
            clean(control, m);
        }
    }
    for (control, codes) in [
        (
            "haas",
            &[
                "M10", "M11", "M31", "M33", "M34", "M41", "M73", "M83", "M138",
            ][..],
        ),
        ("centroid", &["M10", "M41", "M108", "M300"]),
        ("linuxcnc", &["M48", "M49", "M51", "M66 P1 L0", "M70"]),
        ("tormach", &["M48", "M59", "M207", "M301"]),
        ("mach3", &["M48", "M49"]),
        ("mach4", &["M48", "M49", "M66 P1 L0"]),
    ] {
        for m in codes {
            clean(control, m);
        }
    }
}

#[test]
fn an_output_is_a_warning() {
    for (control, m) in [
        ("haas", "M21"),
        ("haas", "M59 P90"),
        ("centroid", "M94"),
        ("linuxcnc", "M64 P0"),
        ("tormach", "M64 P0"),
        ("mach4", "M62 P1"),
        ("fanuc", "M19"),
    ] {
        let want = [vec![], vec![("m-code-unsure", 5)]];
        assert_eq!(of(control, m), want, "{control}: {m}");
    }
}

#[test]
fn m25_of_centroid_takes_z_home() {
    // From Z-1 in the stock: with Z still there, the rapid would cut.
    clean("centroid", "G1 Z-1. F100.\nM25\nG0 X-10. Y0.\nG0 Z5.");
    let [errors, _] = of("centroid", "G0 X0. M25");
    assert_eq!(errors, [("code-not-interpreted", 5)]);
}

#[test]
fn a_word_that_nothing_takes_on_a_straight_move_is_reported() {
    for control in OPEN {
        for word in ["P3", "Q2."] {
            let want = [vec![], vec![("word-not-read", 5)]];
            assert_eq!(of(control, &format!("G1 X5. F100. {word}")), want);
        }
        // They belong to another code of the block.
        clean(control, "G4 P1.");
        clean(control, "G43 H1 Z5.");
    }
    for control in RS274 {
        let want = [vec![], vec![("word-not-read", 5)]];
        assert_eq!(of(control, "G1 X5. F100. H2"), want, "{control}");
    }
    // An H alone selects an offset there (`length_offsets.rs`).
    clean("haas", "G0 Z5. H1");
    clean("linuxcnc", "G64 P0.01 G1 X5. F100.");
    clean("haas", "G0 X5. E50.");
}

// #171: `src/start_modes.rs`.

fn warnings(control: &str, program: &str) -> Vec<(&'static str, usize)> {
    let o = run(control, program, None);
    assert_eq!(found(&o, Error), [], "{control}: {program}");
    found(&o, Warning)
}

#[test]
fn a_mode_that_the_program_does_not_set_is_a_warning() {
    for control in ["fanuc", "haas", "linuxcnc", "tormach", "centroid"] {
        let p = |modes: &str| {
            format!(
                "G21 {modes}\nT1 M6\nM3 S1000\nG0 X5. Y0. Z5.\nG1 Z0. F100.\nG3 X5. Y0. I-5. J0.\n\
                 G1 X0.\nG3 X5. Y0. R2.5\nM30\n"
            )
        };
        assert_eq!(warnings(control, &p("G90 G17")), [], "{control}");
        assert_eq!(warnings(control, &p("G17")), [("distance-unset", 4)]);
        assert_eq!(warnings(control, &p("G90")), [("plane-unset", 6)]);
        // G90 later in the program does not set the mode of the moves before it.
        let late = "G21 G17\nT1 M6\nG0 X5. Y0. Z5.\nG90\nG0 X0.\nM30\n";
        assert_eq!(warnings(control, late), [("distance-unset", 3)]);
        let cycle =
            "G21 G90\nT4 M6\nM3 S1000\nG0 X5. Y0. Z5.\nG99 G81 X5. Z-2. R1. F100.\nG80\nM30\n";
        assert_eq!(warnings(control, cycle), [("plane-unset", 5)], "{control}");
        // A dwell and a machine position need neither.
        let none = "G21\nT1 M6\nG4 P1.\nG53 G0 Z0.\nM30\n";
        assert_eq!(warnings(control, none), [], "{control}");
    }
}

// #172: `src/arc_doubt.rs`.

#[test]
fn an_arc_that_does_not_close_is_reported_on_fanuc_haas_and_centroid() {
    let arc = |end: &str| format!("G1 Z0. F100.\nG3 X{end} Y0. I-10. J0.");
    for control in ["fanuc", "haas", "centroid"] {
        let far = [vec![("arc-radius", 6)], vec![]];
        assert_eq!(of(control, &arc("-14.")), far, "{control}");
        let near = [vec![], vec![("arc-radius", 6)]];
        assert_eq!(of(control, &arc("-10.02")), near, "{control}");
        // The rounding of the last decimal.
        clean(control, &arc("-10.001"));
    }
    let [errors, _] = of("linuxcnc", &arc("-10.02"));
    assert_eq!(errors, [("arc-radius", 6)]);
}

// #173: `src/lost_words.rs`.

#[test]
fn an_e_word_is_no_exponent() {
    for control in RS274 {
        for line in ["G1 X1E1 F100.", "X1E1", "G2 X5. Y5. R5. E1 F100."] {
            let [errors, _] = of(control, line);
            assert!(errors.contains(&("word-not-read", 5)), "{control}: {line}");
        }
    }
    // LinuxCNC p.983: the output of M67 and M68.
    let [errors, _] = of("linuxcnc", "M68 E0 Q1.");
    assert_eq!(errors, []);
    // A work offset on Centroid (p.192).
    let [errors, _] = of("centroid", "G0 X5. E2");
    assert_eq!(errors, [("word-not-read", 5)]);
    for control in ["fanuc", "mach4"] {
        let want = [vec![], vec![("word-not-read", 5)]];
        assert_eq!(of(control, "G1 X1.E1 F100."), want, "{control}");
    }
}

#[test]
fn a_comment_that_is_not_closed_is_reported() {
    // FANUC: the comment goes on over the next lines (#204).
    for control in RS274.into_iter().chain(["fanuc"]) {
        let [errors, _] = of(control, "(a G0 X20. Y0.");
        assert_eq!(errors, [("comment-open", 5)], "{control}");
    }
    for control in ["haas", "centroid", "mach4", "mazak"] {
        let [errors, warnings] = of(control, "(a G0 X20. Y0.");
        assert_eq!(errors, [], "{control}");
        assert!(warnings.contains(&("comment-open", 5)), "{control}");
    }
    for control in OPEN {
        clean(control, "(a) G0 X20. (b)");
    }
}

#[test]
fn a_program_with_no_end_is_a_warning() {
    for control in OPEN {
        let cut = format!("{HEAD}G0 Z10.\nM5\n");
        assert_eq!(
            warnings(control, &cut),
            [("no-program-end", 6)],
            "{control}"
        );
        for end in ["M30", "M2"] {
            assert_eq!(warnings(control, &format!("{cut}{end}\n")), [], "{control}");
        }
    }
}

#[test]
fn text_after_an_end_of_file_mark_is_a_warning() {
    for control in OPEN {
        let [errors, warnings] = of(control, "\u{1a}\nG0 X20.");
        assert_eq!(errors, [], "{control}");
        assert!(warnings.contains(&("end-of-file-mark", 5)), "{control}");
        // At the end of the file it is what old editors write.
        let last = format!("{HEAD}M30\n\u{1a}\n");
        assert_eq!(found(&run(control, &last, None), Warning), [], "{control}");
    }
}
