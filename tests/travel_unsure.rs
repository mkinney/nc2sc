//! What the travel check cannot know for sure, and says (#120): a tool with two length offsets, and
//! the work offset after an arc that Grbl may refuse. And the chords of an arc that is scaled down.
//! The programs and the travels are made up for the tests.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

const LIMITS: &str = "0,0,0,100,100,100";

fn run(control: &str, text: &str, limits: &str, offsets: &[&str], lengths: &[&str]) -> Outcome {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut cfg = config(control);
    cfg.travel = Travel::parse(Some(limits), &own(offsets), &own(lengths)).unwrap();
    gcode_sim::run(text, "t.nc", None, &cfg).unwrap()
}

/// The lines of the errors of a rule.
fn errors(o: &Outcome, rule: &str) -> Vec<usize> {
    let all = o.report.issues.iter();
    let of_rule = all.filter(|i| i.rule == rule && i.severity == Severity::Error);
    of_rule.map(|i| i.line).collect()
}

/// `body` from line 5 on, with the machine position and the length of T1 and T2 given.
fn lengths(control: &str, body: &str) -> Outcome {
    let text = format!("G21 G90 G17\nT1 M6\nM3 S1000\nG54\n{body}M2\n");
    let known = ["T1=0", "T2=20"];
    run(control, &text, LIMITS, &["G54=0,0,0"], &known)
}

const NONE: [usize; 0] = [];
const RULE: &str = "travel-tool-length";

#[test]
fn a_tool_with_two_length_offsets_is_an_error() {
    let body = "G0 X50. Y50.\nG43 H1 G0 Z50.\nG43 H2 G0 Z90.\nG43 H1 G0 Z50.\nG43 H2 G0 Z90.\n";
    for control in ["fanuc", "haas", "linuxcnc", "tormach", "centroid", "mach4"] {
        let o = lengths(control, body);
        assert_eq!(errors(&o, RULE), [7], "{control}: {:?}", o.report.issues);
        let text = &o
            .report
            .issues
            .iter()
            .find(|i| i.rule == RULE)
            .unwrap()
            .text;
        assert!(
            text.contains("H1 (line 6)") && text.contains("H2"),
            "{text}"
        );
    }
    // An H with no G43 in its block, and a later use of the tool.
    let o = lengths("fanuc", "G43 H1 G0 Z50.\nH2 Z60.\n");
    assert_eq!(errors(&o, RULE), [6]);
    let back = "G43 H1 G0 Z50.\nT2 M6\nG43 H2 G0 Z50.\nT1 M6\nG43 H11 G0 Z50.\n";
    assert_eq!(errors(&lengths("haas", back), RULE), [9]);
    // By size only the two lengths matter too.
    let text = "G21 G90 G17 G54\nT1 M6\nG43 H1 G0 Z50.\nG43 H2 Z90.\nM2\n";
    let o = run("fanuc", text, "100,100,100", &[], &[]);
    assert_eq!(errors(&o, RULE), [4]);
}

#[test]
fn an_h_beside_a_stop_or_a_transform_code_is_a_length_offset_too() {
    for code in ["G61", "G64", "G9", "G69"] {
        for control in ["fanuc", "haas", "centroid"] {
            let two = |h: &str| {
                let o = lengths(control, &format!("G43 H1 G0 Z50.\n{code} G0 {h} Z90.\n"));
                errors(&o, RULE)
            };
            assert_eq!(two("H2"), [6], "{control} {code}");
            assert_eq!(two("H1"), NONE, "{control} {code}");
            assert_eq!(two(""), NONE, "{control} {code}");
        }
    }
}

#[test]
fn an_h_beside_a_code_that_changes_no_length_is_a_length_offset_too() {
    // Each code passes on its control, and none has an H of its own (ncfacts).
    for (control, code) in [
        ("haas", "G187 P2"),
        ("haas", "G187 P1 E0.01"),
        ("haas", "G103 P1"),
        ("fanuc", "G5.1 Q1"),
        ("fanuc", "G8 P1"),
        ("fanuc", "G15"),
        // No fact says what an H does here, so a second one is not silent.
        ("fanuc", "G91 G28 Z0"),
        ("haas", "G53 G0 Z0."),
    ] {
        let two = |h: &str| {
            lengths(
                control,
                &format!("G43 H1 G0 Z50.\n{code} {h}\nG90 G0 Z90.\n"),
            )
        };
        assert_eq!(errors(&two("H2"), RULE), [6], "{control} {code}");
        for same in ["H1", ""] {
            let o = two(same);
            assert_eq!(errors(&o, RULE), NONE, "{control} {code} {same}");
        }
    }
    // This one has an H of its own, and H0 on the way home is no second length.
    for code in ["G10 L10 P2 R5. H2", "G91 G28 Z0. H0"] {
        let o = lengths("haas", &format!("G43 H1 G0 Z50.\n{code}\n"));
        assert_eq!(errors(&o, RULE), NONE, "{code}");
    }
}

#[test]
fn a_length_given_with_g43_1_is_a_second_length_offset() {
    let to = "G0 Z60.";
    for control in ["linuxcnc", "tormach"] {
        let found = |body: &str| errors(&lengths(control, body), RULE);
        for (one, two) in [
            ("G43 H1", "G43.1 Z20."),
            ("G43.1 Z20.", "G43 H1"),
            ("G43.1 Z20.", "G43.1 Z30."),
        ] {
            let body = format!("{one}\n{to}\n{two}\n{to}\n");
            assert_eq!(found(&body), [7], "{control} {one} {two}");
        }
        // One length, given twice in one way.
        let same = format!("G43.1 Z20.\n{to}\nG43.1 Z20.0\n{to}\n");
        assert_eq!(found(&same), NONE, "{control}");
    }
    let o = lengths("linuxcnc", "G43 H1\nG43.1 Z20.\nG0 Z90.\n");
    let found = o.report.issues.iter().find(|i| i.rule == RULE).unwrap();
    let text = &found.text;
    assert!(
        text.contains("H1 (line 5)") && text.contains("G43.1 Z20"),
        "{text}"
    );
}

#[test]
fn one_length_offset_for_each_tool_passes() {
    for body in [
        // The H need not be the T, and may come again; H0 and G49 cancel.
        "G43 H11 G0 Z50.\nG43 H11 G0 Z60.\nG49\n",
        "G43 H1 G0 Z50.\nG43 H0\nG43 H1 G0 Z60.\n",
        "G43 H1 G0 Z50.\nT2 M6\nG43 H2 G0 Z50.\nT1 M6\nG43 H1 G0 Z60.\n",
    ] {
        for control in ["fanuc", "haas", "centroid"] {
            let o = lengths(control, body);
            assert!(o.report.pass, "{control} {body}: {:?}", o.report.issues);
        }
    }
    // Without a travel nothing depends on it.
    let text = "G21 G90 G17 G54\nT1 M6\nG43 H1 G0 Z50.\nG43 H2 Z90.\nM2\n";
    assert_eq!(common::run("fanuc", text, None).report.errors, 0);
}

#[test]
fn a_g43_with_no_h_is_the_offset_of_the_tool_on_linuxcnc() {
    let two = |h: &str| lengths("linuxcnc", &format!("G43\nG0 Z50.\nG43 {h}\nG0 Z60.\n"));
    assert_eq!(errors(&two("H1"), RULE), NONE);
    assert_eq!(errors(&two("H2"), RULE), [7]);
    // H0 is the tool in the spindle there, not an offset of none.
    for control in ["linuxcnc", "tormach", "grblhal"] {
        let zero = |h: &str| {
            let body = format!("G43 H0\nG0 Z50.\nG43 {h}\nG0 Z60.\n");
            errors(&lengths(control, &body), RULE)
        };
        for same in ["H1", "H0", ""] {
            assert_eq!(zero(same), NONE, "{control} {same}");
        }
        assert_eq!(zero("H2"), [7], "{control}");
    }
}

#[test]
fn a_tool_with_two_length_offsets_is_an_error_on_okuma() {
    let run = |h: &str| {
        let text =
            format!("G21 G90 G17\nT1 M6\nG15 H1\nM3 S1000\nG0 X50. Y50.\nG56 H1 Z50.\n{h}\nM2\n");
        let o = run("okuma", &text, LIMITS, &["G15 H1=0,0,0"], &["T1=0"]);
        errors(&o, RULE)
    };
    assert_eq!(run("G56 H2 Z90."), [7]);
    assert_eq!(run("G56 H1 Z90."), NONE);
    // The H of G15 is a work offset. G56 in the block of an M6 is of the tool before it.
    assert_eq!(run("G15 H1\nG0 Z60."), NONE);
    assert_eq!(run("G56 H1 Z60. T2 M6"), NONE);
}

#[test]
fn an_arc_that_grbl_may_refuse_says_that_the_lines_after_it_are_not_sure() {
    let body = |arc: &str| format!("G21 G90 G17 G54\nS5000 M3\nG0 X0 Y0 Z5\n{arc}\nG0 X60\nM30\n");
    let offsets = ["G54=50,0", "G55=0,0"];
    let text = |control: &str, arc: &str| {
        let o = run(control, &body(arc), LIMITS, &offsets, &[]);
        assert_eq!(errors(&o, "arc"), [4], "{control}");
        let found = o.report.issues.iter().find(|i| i.rule == "arc");
        found.unwrap().text.clone()
    };
    let unsure = "the travel of the lines after it is not checked for sure";
    // Impossible, and possible: from the two numbers alone it is not known which.
    for arc in ["G55 G90 G2 X10 Y0 R1 F100", "G55 G2 X10 Y0 R45 F100"] {
        assert!(text("grbl", arc).contains(unsure), "{arc}");
        assert!(!text("linuxcnc", arc).contains(unsure), "{arc}");
    }
}

#[test]
fn the_chords_of_an_arc_are_counted_at_the_size_that_is_cut() {
    let arc = |scale: &str| {
        let mut cfg = config("haas");
        cfg.chord = 1e-8;
        let text = format!(
            "G21 G90 G17 G54\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\n{scale}\nG0 X100. Y0. Z50.\nG2 X100. Y0. I-100. J0. F100\nG50\nM30\n"
        );
        gcode_sim::run(&text, "t.nc", None, &cfg).unwrap()
    };
    let small = arc("G51 X0. Y0. Z0. P0.1");
    assert_eq!(errors(&small, "arc"), NONE, "{:?}", small.report.issues);
    // As many chords as the circle of 10 mm needs: each within 1e-8 mm of it.
    let step = 2.0 * (1.0 - 1e-8 / 10.0_f64).acos();
    let want = (std::f64::consts::TAU / step).ceil();
    let chords = small.program.moves.iter().filter(|m| m.line == 7).count();
    assert!((chords as f64 - want).abs() <= 1.0, "{chords} {want}");
    // At its own size, and larger, it needs too many.
    assert_eq!(errors(&arc("G50"), "arc"), [7]);
    assert_eq!(errors(&arc("G51 X0. Y0. Z0. P2."), "arc"), [7]);
}
