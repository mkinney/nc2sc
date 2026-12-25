//! The Mach3 and Mach4 dialects (#4): the R kept in a cycle, the work offsets, and inverse time
//! feed. Provenance: our own programs, with results known by hand; the rules are those of
//! `data/ncfacts/mach3.jsonl` and `mach4.jsonl`.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const BOTH: [&str; 2] = ["mach3", "mach4"];
/// T2 is a 6 mm ball.
const HEAD: &str = "G21 G90 G17 G94\nT2 M6\nM3 S1000\nG0 X10 Y5 Z5\n";

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// The errors of [`HEAD`] with these lines after it (the first is line 5).
fn errors_of(control: &str, lines: &str) -> Vec<(&'static str, usize)> {
    errors(&run(control, &format!("{HEAD}{lines}\nM30\n"), None))
}

#[test]
fn an_r_alone_in_a_cycle_is_an_error_and_holds_for_the_next_hole() {
    // R is sticky (Mach3 p.129 and p.130); no fact says if the control drills on R alone.
    for control in BOTH {
        let p = format!("{HEAD}G99 G81 Z-2 R1 F100\nR-1\nX-5\nG80\nM30\n");
        let o = run(control, &p, None);
        let found = errors(&o);
        assert!(found.contains(&("cycle", 6)), "{control}: {found:?}");
        // The next hole goes down to the new R at rapid, into the stock.
        assert!(found.contains(&("rapid-into-stock", 7)), "{control}");
        // Not an R of the cycle in force.
        for fine in ["X15 R0.5", "G80 R-1", "G0 Z5\nR-1"] {
            let found = errors_of(control, &format!("G99 G81 Z-2 R1 F100\n{fine}"));
            assert_eq!(found, [], "{control} {fine}");
        }
        let turned = errors_of(control, "G99 G81 Z-2 R1 F100\nG68 R45");
        assert_eq!(turned, [("not-simulated", 6)], "{control}");
        // Beside a dwell it is not dropped in silence.
        let dwell = errors_of(control, "G99 G81 Z-2 R1 F100\nG4 P500 R-1");
        assert_eq!(dwell, [("cycle", 6)], "{control}");
    }
}

#[test]
fn a_work_offset_that_the_facts_do_not_name_is_an_error() {
    // Mach3 p.128. Mach4 p.45: G54.1 P1 to P248 are the older G59 P7 to P254.
    let mach3 = (
        vec!["G54", "G58", "G59", "G59 P1", "G59 P254"],
        vec!["G54.1 P1", "G54.9", "G59.1", "G59 P255", "G59 P1.5"],
    );
    let mach4 = (
        vec!["G54", "G59", "G54.1 P1", "G54.1 P248", "G59 P7", "G59 P254"],
        vec![
            "G54.1",
            "G54.1 P0",
            "G54.1 P249",
            "G54.1 P1.5",
            "G54.9",
            "G59 P6",
            "G59 P255",
        ],
    );
    for (control, (fine, bad)) in [("mach3", mach3), ("mach4", mach4)] {
        for line in fine {
            assert_eq!(errors_of(control, line), [], "{control} {line}");
        }
        for line in bad {
            let found = errors_of(control, line);
            assert_eq!(found, [("work-offset", 5)], "{control} {line}");
        }
    }
}

#[test]
fn each_feed_move_in_g93_needs_its_own_f() {
    // Mach3 p.136, Mach4 p.54.
    for control in BOTH {
        for (lines, bad) in [
            ("G93 G1 Z-1 F60\nX5", Some(6)),
            ("G93\nG1 Z-1 F60\nX5 F60\nY6", Some(8)),
            ("G93 G2 X-10 Y5 R10", Some(5)),
            ("G93 G1 Z-1 F60\nX5 F60\nG0 Z5\nX9", None),
            ("G93 G1 Z-1 F60\nG94 X5 F100\nX6", None),
            ("G93 G1 Z-1 F60\nG95 X5 F0.1\nX6", None),
        ] {
            let want: Vec<_> = bad.map(|l| ("inverse-time", l)).into_iter().collect();
            assert_eq!(errors_of(control, lines), want, "{control} {lines}");
        }
    }
}

#[test]
fn a_cycle_in_g93_is_an_error_on_mach3_and_needs_its_f_on_mach4() {
    // Mach3 p.130. No fact forbids it on Mach4, but each feed move needs its F there (p.54).
    let first = "G93 G98 G81 Z-2 R1 F100";
    assert_eq!(errors_of("mach3", first), [("cycle", 5)]);
    assert_eq!(errors_of("mach4", first), []);
    let next = format!("{first}\nX15");
    assert_eq!(errors_of("mach4", &next), [("inverse-time", 6)]);
    for control in BOTH {
        let after = "G93\nG94 G98 G81 Z-2 R1 F100\nX15";
        assert_eq!(errors_of(control, after), [], "{control}");
    }
}

/// The lines give an error of this rule on their last line, on both controls.
fn refused(rule: &'static str, lines: &[&str]) {
    for control in BOTH {
        for text in lines {
            let want = (rule, 4 + text.lines().count());
            let found = errors_of(control, text);
            assert!(found.contains(&want), "{control} {text}: {found:?}");
        }
    }
}

/// The lines give no error, on both controls.
fn accepted(lines: &[&str]) {
    for control in BOTH {
        for text in lines {
            assert_eq!(errors_of(control, text), [], "{control} {text}");
        }
    }
}

/// M66 waits for an input on Mach4 (p.85), and no fact names it for Mach3 (#170).
fn wait_on_mach4(text: &str) {
    assert_eq!(errors_of("mach4", text), [], "{text}");
    let found = errors_of("mach3", text);
    let unknown = |e: &(&str, usize)| e.0 == "code-not-interpreted";
    assert!(found.len() == 1 && found.iter().all(unknown), "{found:?}");
}

#[test]
fn axis_words_of_a_code_that_no_fact_names_do_not_pass_as_a_move() {
    let bad = ["G1 Z-1 F100\nG5.1 X0 Y0", "G43.1 Z1", "G5.1 Q1"];
    refused("code-not-interpreted", &bad);
    accepted(&["G43 H2 Z4", "G49", "G61", "G64"]);
    // G50.1 (mirror off): no fact says that its axis words are a move, and a kept G81 drills on them.
    let kept = "G98 G81 X5 Y5 Z-2 R1 F100\nG50.1 X20";
    refused(
        "not-simulated",
        &["G1 Z-1 F100\nG50.1 X0 Y0", "G50.1 X0", kept],
    );
    accepted(&["G50.1"]);
}

#[test]
fn an_arc_with_r_or_p_and_no_end_is_an_error() {
    // Mach3 p.121 and Mach4 p.15.
    let good = "G2 X14 Y5 R5 F100";
    let kept = format!("{good}\nR5");
    refused("arc", &["G1 Z-1 F100\nG2 R5", "G3 R5 F100", "G2 P2", &kept]);
    accepted(&["G2\nX14 Y5 R5 F100"]);
    // The P or the R is that of another code.
    for other in ["G4 P1", "G59 P7", "G0 R5"] {
        accepted(&[&format!("{good}\n{other}")]);
    }
    wait_on_mach4(&format!("{good}\nM66 P1 L0"));
}

#[test]
fn a_hole_is_not_lost_through_l() {
    let hole = "G98 G81 X5 Y5 Z-2 R1 F100";
    for bad in ["\nX15 M66 P1 L0", " L-1", " L0.4"] {
        refused("cycle", &[&format!("{hole}{bad}")]);
    }
    refused("cycle", &["G98 G83 Z-2 R1 Q1 F100\nX15 Q-1 M66 P1 L3"]);
    for fine in [" L2", " L0"] {
        accepted(&[&format!("{hole}{fine}")]);
    }
    for fine in ["\nM66 P1 L0\nX15", "\nX15 M66 P1"] {
        wait_on_mach4(&format!("{hole}{fine}"));
    }
}

#[test]
fn an_arc_or_a_cycle_beside_a_machine_position_is_an_error() {
    // Mach3 p.128: G53 needs G0 or G1.
    let bad = [
        "G53 G2 X14 Y5 R5 F100",
        "G53 G81 X5 Y5 Z-2 R1 F100",
        "G28 G81 X5 Y5 Z2 R1 F100",
        "G28 G3 X14 Y5 R5 F100",
        "G30 P2 G83 X5 Y5 Z2 R1 Q1 F100",
    ];
    refused("not-simulated", &bad);
    accepted(&["G53 G0 Z0", "G53 G1 Z0 F100", "G91 G28 G0 Z0", "G28"]);
    accepted(&["G30 P2", "G2 X14 Y5 R5 F100\nG30 P2"]);
}

#[test]
fn cutter_compensation_is_an_error() {
    // The offset can come from P (Mach3 p.126, Mach4 p.76). T1 is in the tool table, so the rules
    // of the other controls would run this path and pass it.
    for control in BOTH {
        for g in ["G41 D1", "G42 D1", "G41 P6"] {
            let lines = format!("{g}\nG1 X30 F100\nY30\nG40 X0");
            assert_eq!(errors_of(control, &lines), [("cutter-comp", 5)], "{g}");
        }
    }
}
