//! Words that nothing uses, M19 and a bare G0 (#113). Our own short programs.

mod common;

use common::{config, h, rules, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "haas", "centroid"];
const END: &str = "G80\nG0 Z5.\nM30\n";

/// The start of a program on the control; the case comes on line 8.
fn head(control: &str) -> String {
    let start = match control {
        "mach3" | "mach4" => "G91.1 G98 G21 G90 G17",
        _ => "G21 G90 G17",
    };
    format!("{start}\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0.\nG0 Z5.\nG1 Z-1. F100.\n")
}

fn of(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter().filter(|i| i.severity == severity);
    all.map(|i| (i.rule, i.line)).collect()
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    of(o, Severity::Error)
}

fn case(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{}{lines}{END}", head(control)), None)
}

/// G2 in force, with a half circle behind it: (-10, 0) is the place of the tool.
const ARC: &str = "G2 X-10. Y0. I-10. J0.\n";

#[test]
fn a_centre_word_beside_a_code_that_takes_none_is_an_error_and_cuts_no_arc() {
    for control in FIVE.into_iter().chain(["mach3", "mach4", "mazak"]) {
        for line in [
            "G4 P100 I5.",
            "G53 I5.",
            "G53 Z0. I5.",
            "G28 Z6. I5.",
            "G30 Z6. J5.",
        ] {
            let o = case(control, &format!("{ARC}{line}\n"));
            let found = errors(&o);
            assert!(
                found.contains(&("word-not-read", 9)),
                "{control} {line}: {found:?}"
            );
            assert!(!found.contains(&("arc-turns", 9)), "{control} {line}");
            // The full circle about (-5, 0) would come to (-5, 5).
            assert_eq!(h(&o.dexel, -5.05, 5.05), 0.0, "{control} {line}");
        }
    }
}

#[test]
fn a_dwell_and_an_arc_in_one_block_stay_as_they_were() {
    // RS-274 has G4 and G2 in two groups, and G4 takes no axis word.
    for control in ["linuxcnc", "tormach"] {
        let o = case(control, "G4 P1 G1 X9. Y0.\nG53 G0 Z0.\nG28 Z6.\n");
        assert_eq!(errors(&o), [], "{control}");
    }
}

#[test]
fn a_centre_word_on_a_straight_move_beside_a_dwell_is_an_error() {
    for control in ["linuxcnc", "tormach", "haas", "mach3"] {
        let at_8 = |lines: &str| rules(&case(control, lines)).contains(&("word-not-read", 8));
        for line in ["G4 P1 G1 X5. I5.", "G4 P1 X5. J5."] {
            let found = errors(&case(control, &format!("{line}\n")));
            let n = found.iter().filter(|e| **e == ("word-not-read", 8)).count();
            assert_eq!(n, 1, "{control} {line}: {found:?}");
        }
        // The move is run.
        let o = case(control, "G4 P1 G1 X5. I5.\n");
        assert_eq!(h(&o.dexel, 5.05, 0.05), -1.0, "{control}");
        // An arc uses the word, also when its G2 is from an earlier block.
        assert!(!at_8("G4 P1 G2 X-10. Y0. I-10.\n"), "{control}");
        let o = case(control, &format!("{ARC}G4 P1 X10. Y0. I10.\n"));
        assert!(!rules(&o).contains(&("word-not-read", 9)), "{control}");
        // G4 and G53 are of one group, so nothing of the block is run (#100).
        let o = case(control, &format!("{ARC}G4 P1 G53 Z0. I5.\n"));
        assert!(errors(&o).contains(&("modal-group", 9)), "{control}");
    }
}

#[test]
fn a_mirror_cancel_makes_no_move_and_no_arc() {
    for control in ["linuxcnc", "tormach", "haas", "centroid"] {
        for line in ["G50.1 X0. I5.", "G50.1 X0."] {
            let o = case(control, &format!("{ARC}{line}\n"));
            assert_eq!(errors(&o), [("not-simulated", 9)], "{control} {line}");
        }
    }
    let o = case("mazak", &format!("{ARC}G50.1 X0. I5.\n"));
    assert_eq!(errors(&o), [("word-not-read", 9)]);
    assert_eq!(h(&o.dexel, -5.05, 5.05), 0.0);
    // FANUC and Mazak have the code: its axes are no move, and no error.
    for control in ["fanuc", "mazak"] {
        let o = case(control, "G50.1 X0.\n");
        assert_eq!(errors(&o), [], "{control}");
        let o = case(control, "G50.1 X0. I5.\n");
        assert_eq!(errors(&o), [("word-not-read", 8)], "{control}");
    }
}

#[test]
fn a_centre_word_across_the_plane_is_an_error_or_what_the_manual_says() {
    let helix = |k: &str| format!("G3 X10. Y0. Z-3. I-10. {k}\n");
    for control in FIVE.into_iter().chain(["mach3", "mach4", "mazak"]) {
        let ignored = control == "centroid"; // mill manual p.274
        let o = case(control, &helix("K1."));
        let found = if ignored {
            vec![]
        } else {
            vec![("word-not-read", 8)]
        };
        assert_eq!(errors(&o), found, "{control}");
        assert!(rules(&o).contains(&("word-not-read", 8)), "{control}");
        // A zero is no error: posts write it.
        let o = case(control, &helix("K0."));
        assert_eq!(errors(&o), [], "{control}");
        let warned = of(&o, Severity::Warning).contains(&("word-not-read", 8));
        assert_eq!(warned, !ignored, "{control}");
        let o = case(control, &helix(""));
        assert!(!rules(&o).contains(&("word-not-read", 8)), "{control}");
    }
    // In G18 it is J.
    let o = case("linuxcnc", "G18 G3 X8. Z-1. I-1. K0. J1.\n");
    assert_eq!(errors(&o), [("word-not-read", 8)]);
    // Mazak takes the R and ignores I, J and K (p.52).
    let o = case("mazak", "G3 X-10. Y0. Z-1. R10. K1.\n");
    assert!(!rules(&o).contains(&("word-not-read", 8)));
}

#[test]
fn grbl_and_grblhal_take_the_centre_words_of_their_own_facts() {
    let grbl = head("grbl").replace(" M6", "");
    let text = format!("{grbl}G3 X10. Y0. Z-3. I-10. K1.\nG0 Z5.\nM30\n");
    assert_eq!(errors(&run("grbl", &text, None)), [("word-not-read", 8)]);
    let o = case("grblhal", "G3 X10. Y0. Z-3. I-10. K1.\n");
    assert_eq!(errors(&o), []);
    assert!(rules(&o).contains(&("word-not-read", 8)));
    // One message for a G53 that grblHAL refuses.
    let o = case("grblhal", "G53 I5.\n");
    assert_eq!(errors(&o), [("not-on-control", 8)]);
}

#[test]
fn an_l_that_nothing_takes_is_an_error() {
    for control in FIVE
        .into_iter()
        .chain(["grblhal", "mach3", "mach4", "mazak"])
    {
        let o = case(control, "G1 X0. L2\n");
        assert_eq!(errors(&o), [("word-not-read", 8)], "{control}");
        // The move is run, once.
        assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0, "{control}");
        let o = case(control, "G4 P1. L2\n");
        assert_eq!(errors(&o), [("word-not-read", 8)], "{control}");
        // On Centroid it is the feed of this block (mill manual p.226).
        let o = case(control, "G28 Z6. L200.\n");
        let found = errors(&o).contains(&("word-not-read", 8));
        assert_eq!(found, control != "centroid", "{control}");
    }
}

#[test]
fn an_l_with_a_code_that_takes_it_is_no_error() {
    let o = case("linuxcnc", "M66 P0 L0 G1 X9.\n");
    assert!(!rules(&o).contains(&("word-not-read", 8)));
    for control in FIVE {
        let o = case(control, "G0 Z5.\nG99 G81 X0. Y0. Z-2. R1. L1 F100.\n");
        assert!(!rules(&o).contains(&("word-not-read", 9)), "{control}");
    }
}

#[test]
fn m19_stops_the_spindle_until_the_next_m3_or_m4() {
    for control in FIVE.into_iter().chain(["mach3", "mach4", "mazak"]) {
        let m19 = if matches!(control, "linuxcnc" | "tormach") {
            "M19 R0 Q2"
        } else {
            "M19"
        };
        let o = case(control, &format!("{m19}\nG1 X0.\n"));
        // Where no fact says that M19 stops the spindle, the cut is a warning (#106).
        if matches!(control, "linuxcnc" | "tormach" | "haas") {
            assert_eq!(errors(&o), [("cut-spindle-off", 9)], "{control}");
        } else {
            assert_eq!(errors(&o), [], "{control}");
            assert!(rules(&o).contains(&("spindle-unsure", 9)), "{control}");
        }
        let o = case(control, &format!("{m19}\nM3\nG1 X0.\n"));
        assert_eq!(errors(&o), [], "{control}");
        assert!(
            !rules(&o).iter().any(|r| r.0 == "spindle-unsure"),
            "{control}"
        );
    }
}

#[test]
fn a_g0_with_no_axis_word_ends_the_cycle_data() {
    for control in FIVE.into_iter().chain(["mazak", "grblhal"]) {
        for g in ["G0", "G1"] {
            let cycle = format!("G0 Z5.\nG81 X0. Y0. Z-4. R1. F100.\n{g}\nG81 X5.\n");
            let o = case(control, &cycle);
            assert_eq!(errors(&o), [("cycle", 11)], "{control} {g}");
            assert_eq!(h(&o.dexel, 5.05, 0.05), 0.0, "{control} {g}");
        }
        // With no G0 between them, the data is kept.
        let o = case(control, "G0 Z5.\nG81 X0. Y0. Z-4. R1. F100.\nG81 X5. Y0.\n");
        if control != "grblhal" {
            assert_eq!(errors(&o), [], "{control}");
        }
    }
}

#[test]
fn an_unused_word_fails_the_run_with_the_facts_too() {
    let mut cfg = config("linuxcnc");
    cfg.facts_dir = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/data/ncfacts").into());
    let text = format!("{}G1 X0. L2\n{END}", head("linuxcnc"));
    let o = gcode_sim::run(&text, "t.nc", None, &cfg).unwrap();
    assert!(!o.report.pass);
}
