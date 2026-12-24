//! Two codes of one modal group in a block (#100), a block with only text (#102), and a code with
//! more than one decimal (#103). Provenance: our own programs, with results known by hand; the
//! rules are those of `src/modal_groups.rs`.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

/// T1 is a 6 mm flat end mill, over X0 Y0. The head has 4 lines.
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\n";
const OLDER: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "centroid", "haas"];
const MACH: [&str; 2] = ["mach3", "mach4"];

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
fn two_codes_of_one_group_are_an_error_in_any_order() {
    for control in OLDER.into_iter().chain(MACH) {
        for line in [
            "G1 G2 X10. I5. J0. F100.",
            "G2 G1 X10. I5. J0. F100.",
            "G17 G18 G1 X10. F100.",
            "G90 G91 G1 X10. F100.",
            "G91 G90 G1 X10. F100.",
            "G20 G21 G1 X10. F100.",
            "G81 G83 X5. Z-3. R1. Q1. F100.",
            "G0 G81 X5. Z-3. R1. F100.",
            "G54 G55",
            "G98 G99",
            "G93 G94",
            "G43 G49 H1",
            "G61 G64",
            "M3 M5",
        ] {
            let o = after_head(control, line);
            let found = errors(&o);
            assert!(
                found.contains(&("modal-group", 5)),
                "{control} {line}: {found:?}"
            );
        }
    }
}

#[test]
fn none_of_the_group_is_run_and_the_axes_are_not_known_after_it() {
    for control in OLDER {
        // The arc and the line cut two shapes: neither is cut, nor is a later block in that mode.
        let o = after_head(control, "G1 Z-1. F100.\nG1 G2 X10. I5. J0.\nX15.");
        assert_eq!(errors(&o), [("modal-group", 6)], "{control}");
        assert_eq!(h(&o.dexel, 10.05, 0.05), 0.0, "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0, "{control}");
        // G91 stays off, so the X is not a distance after it.
        let o = after_head(control, "G90 G91 G1 X10. F100.\nG0 X0.\nG1 Z-1.");
        assert_eq!(errors(&o), [("modal-group", 5)], "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0, "{control}");
    }
}

#[test]
fn the_same_code_twice_is_an_error_only_where_the_control_refuses_it() {
    for (control, want) in [
        ("linuxcnc", vec![("modal-group", 5)]),
        ("tormach", vec![("modal-group", 5)]),
        ("haas", vec![("modal-group", 5)]),
        ("mach3", vec![("modal-group", 5)]),
        ("fanuc", vec![]),
        ("centroid", vec![]),
        ("mach4", vec![]),
    ] {
        let o = after_head(control, "G1 G1 X5. F100.");
        assert_eq!(errors(&o), want, "{control}");
    }
}

#[test]
fn g80_beside_a_motion_code_gets_one_error_of_one_check() {
    let hole = "X5. Y0. Z-3. R1. F100.";
    let (mode, group) = (Some("no-motion-mode"), Some("modal-group"));
    // Mazak: `tests/block_codes.rs`.
    // `G80 G0`, `G80 G81`, `G81 G80` and `G80 G0 G81`: `block_codes.rs` (#112), and what it does not
    // report is of the groups here.
    for (control, want) in [
        ("linuxcnc", [mode, mode, mode, mode]),
        ("tormach", [mode, mode, mode, mode]),
        ("haas", [None, mode, mode, mode]),
        ("fanuc", [None, None, group, mode]),
        ("centroid", [None, None, group, mode]),
        ("mach3", [None, None, group, group]),
        ("mach4", [None, None, group, group]),
    ] {
        let blocks = [
            "G80 G0 X5.".to_string(),
            format!("G80 G98 G81 {hole}"),
            "G81 G80".to_string(),
            format!("G80 G0 G81 {hole}"),
        ];
        for (block, want) in blocks.iter().zip(want) {
            let want: Vec<_> = want.into_iter().map(|rule| (rule, 5)).collect();
            assert_eq!(
                errors(&after_head(control, block)),
                want,
                "{control} {block}"
            );
        }
    }
}

/// `cycle_block.rs` has the check of G28, G30 and G53, and `block_codes.rs` that of G68 and G69.
#[test]
fn a_pair_with_a_check_of_its_own_gets_that_error_only() {
    for control in OLDER.into_iter().chain(MACH) {
        let o = after_head(control, "G28 G53 Z0.");
        assert_eq!(errors(&o), [("motion-codes", 5)], "{control}");
    }
    let o = after_head("fanuc", "G69 G68 X0. Y0. R90.\nG0 X5. Y0.\nG69");
    assert!(errors(&o).iter().all(|e| e.0 != "modal-group"));
    let o = after_head("fanuc", "G68 G69 X0. Y0. R90.");
    let found = errors(&o);
    assert!(!found.is_empty() && found.iter().all(|e| e.0 != "modal-group"));
}

/// The block drills nothing, so its levels are not checked; those of the next hole are.
#[test]
fn a_count_of_zero_does_not_check_the_kept_levels() {
    let first = "G91 G99 G81 X0. Y0. Z-3. R-4. F100.\n";
    let o = after_head("haas", &format!("{first}G90 X10. L0\nG80"));
    assert_eq!(errors(&o), []);
    let o = after_head("haas", &format!("{first}G90 X10. L0\nX15.\nG80"));
    assert_eq!(errors(&o), [("cycle", 7)]);
}

#[test]
fn a_block_with_one_code_of_each_group_is_good() {
    let all = "G17 G21 G90 G94 G40 G49 G54 G98 G0 X1. M8";
    for control in OLDER.into_iter().chain(MACH).chain(["mazak"]) {
        for line in [
            all,
            "G17 G40 G49 G80 G90 G94",
            "G91 G28 Z0.\nG90",
            "G53 G49 G0 Z0.",
        ] {
            // A move after M30 is not run: only the block itself counts.
            let o = after_head(control, line);
            let clash = errors(&o).iter().any(|e| e.0 == "modal-group");
            assert!(!clash, "{control} {line}: {:?}", o.report.issues);
        }
    }
}

#[test]
fn mazak_reads_g90_and_g91_in_one_block() {
    let o = after_head("mazak", "G90 X1. G91 Y1.");
    assert!(!errors(&o).iter().any(|e| e.0 == "modal-group"));
    for line in ["G17 G18", "G20 G21", "G98 G99"] {
        let o = after_head("mazak", line);
        assert!(errors(&o).contains(&("modal-group", 5)), "{line}");
    }
}

#[test]
fn a_block_with_only_text_is_an_error() {
    for control in OLDER.into_iter().chain(MACH) {
        for line in ["123", "-1.5", "123 (T1)", "/ 5", "?"] {
            let o = after_head(control, &format!("{line}\nG0 X5."));
            assert_eq!(errors(&o), [("word-format", 5)], "{control}: {line}");
        }
        for line in ["", "(123)", "; 123", "/", "N10"] {
            let o = after_head(control, &format!("{line}\nG0 X5."));
            assert_eq!(errors(&o), [], "{control}: {line}");
        }
    }
}

#[test]
fn text_after_a_percent_sign_is_never_silent() {
    for (control, severity) in [
        ("linuxcnc", Severity::Error),
        ("haas", Severity::Error),
        ("tormach", Severity::Warning),
        ("fanuc", Severity::Warning),
        ("centroid", Severity::Warning),
        ("mach4", Severity::Warning),
    ] {
        let o = run(control, &format!("%1234\n{HEAD}M30\n"), None);
        let found: Vec<_> = (o.report.issues.iter())
            .filter(|i| i.rule == "word-format")
            .map(|i| (i.line, i.severity))
            .collect();
        assert_eq!(found, [(1, severity)], "{control}");
        // The mark alone, and the mark with a comment or a byte order mark, stop nothing.
        for first in ["%", "% (part 7)", "\u{feff}%"] {
            let o = run(control, &format!("{first}\n{HEAD}M30\n%\n"), None);
            assert_eq!(errors(&o), [], "{control}: {first}");
        }
    }
}

#[test]
fn a_colon_line_is_a_comment_on_centroid() {
    assert_eq!(errors(&after_head("centroid", ": 123")), []);
    assert_eq!(errors(&after_head("fanuc", ": 123")), [("word-format", 5)]);
}

#[test]
fn a_code_with_two_decimals_is_not_rounded() {
    for control in OLDER.into_iter().chain(MACH) {
        let o = after_head(control, "G1.04 Z-2. F100.");
        assert_eq!(errors(&o), [("code-not-interpreted", 5)], "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control}");
        // The program goes on, so the rapid into the stock is seen.
        let o = after_head(control, "M30.01\nG0 Z-1.");
        let found = errors(&o);
        assert_eq!(found[0], ("code-not-interpreted", 5), "{control}");
        assert!(found.iter().any(|e| e.1 == 6), "{control}: {found:?}");
        // Zeros after the first decimal change nothing.
        let o = after_head(control, "G01.00 X5. F100.");
        assert_eq!(errors(&o), [], "{control}");
    }
}
