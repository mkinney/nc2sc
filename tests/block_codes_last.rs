//! M words of one group (tool change, orient, user codes, an end beside a stop), a G33.1 clash that
//! leaves no motion in force, a lone R between Haas holes, and a FANUC number after `:` (#100, #102,
//! #103). Provenance: our own programs, with results known by hand; the rules are those of
//! `src/modal_groups.rs`, `src/block_m_codes.rs`, `src/threads.rs` and `src/cycles.rs`.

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
fn two_m_words_of_the_change_orient_and_user_groups_are_an_error() {
    for (control, line) in [
        ("linuxcnc", "T1 M6 M6"),
        ("tormach", "T1 M6 M6"),
        ("mach3", "T1 M6 M6"),
        ("linuxcnc", "M19 R0 Q2 M3"),
        ("linuxcnc", "M5 M19 R0 Q2"),
        ("tormach", "M19 R0 Q2 M3"),
        ("linuxcnc", "M100 M101"),
    ] {
        let found = errors(&after_head(control, line));
        assert!(
            found.contains(&("modal-group", 5)),
            "{control} {line}: {found:?}"
        );
    }
    // No fact puts M19 in a group on PathPilot, and after M5 M19 the spindle stands still anyway.
    for (control, line) in [
        ("linuxcnc", "T1 M6"),
        ("linuxcnc", "T1 M6 M8"),
        ("linuxcnc", "M19 R0 Q2"),
        ("linuxcnc", "M5\nM19 R0 Q2\nM3"),
        ("tormach", "M5 M19 R0 Q2"),
        ("mach3", "T1 M6 M3"),
    ] {
        let found = errors(&after_head(control, line));
        let clash = found.iter().any(|e| e.0 == "modal-group");
        assert!(!clash, "{control} {line}: {found:?}");
    }
}

#[test]
fn an_end_beside_a_stop_does_not_end_the_run() {
    for control in ["linuxcnc", "tormach", "mach3"] {
        for line in ["M0 M30", "M30 M0", "M1 M2"] {
            let found = errors(&after_head(control, &format!("{line}\nG0 Z-1.")));
            assert!(found.contains(&("modal-group", 5)), "{control} {line}");
            assert!(
                found.contains(&("rapid-into-stock", 6)),
                "{control} {line}: {found:?}"
            );
        }
        // Each of the two ends the program, so it ends.
        let found = errors(&after_head(control, "M2 M30\nG0 Z-1."));
        assert_eq!(found, [("modal-group", 5), ("after-end", 6)], "{control}");
    }
}

#[test]
fn a_g33_1_clash_leaves_no_motion_in_force_in_any_order() {
    for control in ["linuxcnc", "tormach"] {
        for line in ["G33.1 G1 Z-2. K1. F100.", "G1 G33.1 Z-2. K1. F100."] {
            let o = after_head(control, &format!("{line}\nZ-3."));
            assert_eq!(errors(&o), [("rigid-tap", 5)], "{control} {line}");
            assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control} {line}");
        }
    }
}

#[test]
fn a_lone_r_between_haas_holes_is_not_forgotten() {
    let first = "G99 G81 X0. Y0. Z-4. R1. F100.\n";
    for (r, next) in [
        ("G91 R-8.", "X5."),
        ("R-8.\nG91", "X5."),
        ("G91 R-8.", "G90 X5."),
        ("G91\nR-8. M8", "X5."),
    ] {
        let o = after_head("haas", &format!("{first}{r}\n{next}\nG90 G80"));
        let found = errors(&o);
        assert!(
            found.iter().any(|e| e.0 == "cycle"),
            "{r} {next}: {found:?}"
        );
        assert_eq!(h(&o.dexel, 5.05, 0.05), 0.0, "{r} {next}");
    }
    // The angle of a spindle orientation is no level.
    let o = after_head("haas", &format!("{first}M19 R90.\nM3\nX5.\nG80"));
    assert_eq!(errors(&o), []);
    assert_eq!(h(&o.dexel, 5.05, 0.05), -4.0);
}

#[test]
fn a_number_after_a_colon_at_the_start_is_a_warning_on_fanuc() {
    let words = |o: &Outcome| -> Vec<_> {
        let all = o.report.issues.iter().filter(|i| i.rule == "word-format");
        all.map(|i| (i.line, i.severity)).collect()
    };
    let o = run("fanuc", &format!("%\n:1234\n{HEAD}M30\n%\n"), None);
    assert_eq!(words(&o), [(2, Severity::Warning)]);
    assert_eq!(errors(&o), []);
    for (control, program) in [
        ("fanuc", format!("{HEAD}:2000\nG1 Z-1. F100.\nM30\n")),
        ("fanuc", format!(":12.5\n{HEAD}M30\n")),
        ("fanuc", format!(":\n{HEAD}M30\n")),
        ("haas", format!(":1234\n{HEAD}M30\n")),
    ] {
        let found = words(&run(control, &program, None));
        assert_eq!(found.len(), 1, "{control} {program}");
        assert_eq!(found[0].1, Severity::Error, "{control} {program}");
    }
}

#[test]
fn the_text_for_two_one_shot_codes_on_mach4_says_that_it_is_not_known() {
    let text = |control: &str| {
        let o = after_head(control, "G9 G53 G0 Z0.");
        let all = o.report.issues.iter();
        let mut texts = all.filter(|i| i.rule == "modal-group").map(|i| &i.text);
        texts.next().cloned().unwrap_or_default()
    };
    assert!(text("mach4").contains("no fact says"), "{}", text("mach4"));
    assert!(text("fanuc").contains("keeps only the last"));
}
