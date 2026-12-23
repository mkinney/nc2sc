//! Text after M2 or M30 and after a `%` (#111, #115), the coordinate limit on an arc (#111), and
//! the forms of M98 (#115). Our own short programs.

mod common;

use common::{h, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "haas", "centroid"];
const ALL: [&str; 10] = [
    "linuxcnc", "tormach", "fanuc", "haas", "centroid", "grbl", "grblhal", "mach3", "mach4",
    "mazak",
];
const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG1 Z1. F300.\n";
/// A step down, as a subprogram.
const SUB: &str = "G91 G1 Z-1. F300.\nG90\nM99\n";

const NONE: [usize; 0] = [];

/// Five lines. Grbl has no M6: its T names the tool.
fn head(control: &str) -> String {
    if control == "grbl" {
        return HEAD.replace(" M6", "");
    }
    HEAD.to_string()
}

fn of(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter().filter(|i| i.severity == severity);
    all.map(|i| (i.rule, i.line)).collect()
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    of(o, Severity::Error)
}

fn warns_after_end(o: &Outcome) -> Vec<usize> {
    let all = of(o, Severity::Warning).into_iter();
    all.filter(|w| w.0 == "after-end").map(|w| w.1).collect()
}

#[test]
fn program_text_after_the_end_is_an_error_at_its_first_line() {
    for control in ALL {
        for (end, line) in [
            ("M30\nO0002\nG1 X20.\nM30\n", 7),
            ("M30\n\n(NEXT)\nG1 X20.\n", 9),
            ("M2\nG1 X20.\n", 7),
            ("M30\nO0002\nG1 X20.\n", 7),
            ("M30\n%\nG1 X20.\n", 8),
        ] {
            let o = run(control, &format!("{}{end}", head(control)), None);
            assert_eq!(errors(&o), [("after-end", line)], "{control} {end:?}");
            assert!(!o.report.pass);
        }
        let o = run(control, &format!("{}M30\n% G1 X10.\n", head(control)), None);
        // On Mach3 a line that starts with % is a comment (Mach3Mill p.116).
        let found = if control == "mach3" {
            vec![]
        } else {
            vec![("after-end", 7)]
        };
        assert_eq!(errors(&o), found, "{control}");
    }
}

#[test]
fn an_ordinary_end_gives_no_message() {
    for control in ALL {
        for end in [
            "M30\n",
            "M30\n%\n",
            "M30\n%\n\n(END)\n",
            "M30\nM30\n",
            "M2\nN90 M30\n",
            "M30\n% (END)\n",
            "M30\n\u{1a}",
            "M30\n%\n\0\0\n",
            "M5\nM30\nM9\n",
        ] {
            let o = run(control, &format!("%\n{}{end}", head(control)), None);
            assert_eq!(errors(&o), [], "{control} {end:?}");
            assert_eq!(warns_after_end(&o), NONE, "{control} {end:?}");
        }
    }
}

#[test]
fn a_subprogram_that_is_called_gives_no_message_and_another_one_a_warning() {
    for control in ["linuxcnc", "tormach", "fanuc", "haas"] {
        // O9 calls O10, so both are run.
        let subs = format!("O9\nM98 P10\nM99\nO10\n{SUB}");
        let text = format!("{HEAD}M98 P9\nM30\n{subs}%\n");
        let o = run(control, &text, None);
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(warns_after_end(&o), NONE, "{control}");
        let o = run(control, &format!("{HEAD}M98 P10\nM30\n{subs}%\n"), None);
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(warns_after_end(&o), [8], "{control}");
        // Moves with no label below it are no subprogram.
        let text = format!("{HEAD}M98 P9\nM30\n{subs}G1 X20.\n");
        let o = run(control, &text, None);
        assert_eq!(errors(&o), [("after-end", 15)], "{control}");
    }
    let text = |p: u32| format!("{HEAD}M97 P{p}\nM30\nN100 G91 G1 Z-1.\nG90\nM99\nN200\n{SUB}");
    for (p, line) in [(100, 11), (200, 8)] {
        let o = run("haas", &text(p), None);
        assert_eq!(errors(&o), [], "{p}");
        assert_eq!(warns_after_end(&o), [line], "{p}");
    }
}

#[test]
fn an_o_word_sub_after_the_end_is_named() {
    for control in ["linuxcnc", "tormach"] {
        let o = run(
            control,
            &format!("{HEAD}M2\no9 sub\nG1 X20.\no9 endsub\n"),
            None,
        );
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(warns_after_end(&o), [7], "{control}");
    }
}

#[test]
fn okuma_reports_the_text_after_its_end_too() {
    let main = "G21 G90 G17\nG15 H1\nM30\n";
    let of_rule = |text: &str| {
        let o = run("okuma", text, None);
        let found = errors(&o).into_iter().filter(|e| e.0 == "after-end");
        found.map(|e| e.1).collect::<Vec<_>>()
    };
    assert_eq!(of_rule(main), NONE);
    assert_eq!(of_rule(&format!("{main}O2\nG1 X20.\nM30\n")), [4]);
}

#[test]
fn text_after_the_closing_percent_is_run_with_a_warning_where_no_fact_ends_it() {
    for control in ["grbl", "grblhal", "mach4", "mazak"] {
        let main = format!("%\n{}G1 Z-1.\nG0 Z5.\n%\n", head(control));
        let o = run(control, &main, None);
        assert_eq!(warns_after_end(&o), NONE, "{control}");
        let o = run(control, &format!("{main}\nG1 Z-3.\nG0 Z5.\n"), None);
        assert_eq!(warns_after_end(&o), [11], "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), -3.0, "{control}");
    }
}

#[test]
fn an_arc_is_over_the_limit_between_two_chord_ends() {
    for control in ["linuxcnc", "sinumerik"] {
        let unit = if control == "sinumerik" { "G71" } else { "G21" };
        let arc = |x: &str| {
            let o = run(
                control,
                &format!("G17 G90 {unit}\nG0 X{x} Y1 Z0\nG3 J-1 F100\nM30\n"),
                None,
            );
            errors(&o).into_iter().filter(|e| e.0 == "arc").count()
        };
        // The circle reaches 1 mm past its start.
        assert_eq!(arc("999999.001"), 1, "{control}");
        assert_eq!(arc("999998.999"), 0, "{control}");
    }
    // A clockwise arc, and one that stays on this side of the limit.
    let over = |lines: &str| {
        let o = run("haas", &format!("G17 G90 G21\n{lines}M30\n"), None);
        errors(&o).iter().filter(|e| e.0 == "arc").count()
    };
    assert_eq!(over("G0 X0. Y-999999.001 Z0.\nG2 X-2. I-1. F100.\n"), 1);
    assert_eq!(over("G0 X0. Y-999999.001 Z0.\nG3 X-2. I-1. F100.\n"), 0);
}

/// Turned by 45 degrees, the circle of 1 mm reaches farthest along X at a programmed 45 degrees.
#[test]
fn a_rotated_arc_is_over_the_limit_where_it_is_cut() {
    let arcs = |x: &str| {
        let text = format!(
            "G17 G90 G21\nG0 X0. Y0. Z0.\nG68 X0. Y0. R45.\nG0 X{x} Y-707106.\nG3 I-1. F100.\nG69\nM30\n"
        );
        let o = run("fanuc", &text, None);
        errors(&o).iter().filter(|e| e.0 == "arc").count()
    };
    assert_eq!(arcs("707107.3"), 1);
    assert_eq!(arcs("707107.0"), 0);
}

/// The radius goes from that of the start to that of the end, so the farthest point is not at 0
/// degrees: this arc is 0.0004 mm over the limit, about 2 degrees past it.
#[test]
fn an_arc_whose_radius_grows_is_over_the_limit_beside_the_axis() {
    let arcs = |control: &str, start: &str, end: &str| {
        let arc =
            format!("G0 X{start} Y-0.019999 Z0.\nG3 X{end} Y0.100313 I-0.999800 J0.019999 F100.\n");
        let o = run(control, &format!("G17 G90 G21\n{arc}M30\n"), None);
        errors(&o).iter().filter(|e| e.0 == "arc").count()
    };
    for control in ["linuxcnc", "tormach"] {
        assert_eq!(arcs(control, "999999.998600", "999999.998580"), 1);
        assert_eq!(arcs(control, "999999.998100", "999999.998080"), 0);
    }
}

#[test]
fn a_sinumerik_move_over_the_limit_is_refused_with_its_modes() {
    let o = run(
        "sinumerik",
        "G17 G71 G90\nT1 M6\nS5000 M3\nG0 X1 Y1 Z1\nG70 G1 X40000 F100 M30\nG0 X5 Y1 Z1\nG1 Z-1\nM30\n",
        None,
    );
    let found = errors(&o);
    assert!(found.contains(&("out-of-range", 5)), "{found:?}");
    // The M30 of the block does not end the program, and its G70 does not hold: X5 is 5 mm.
    assert!(!found.contains(&("after-end", 6)), "{found:?}");
    assert_eq!(h(&o.dexel, 5.05, 1.05), -1.0);
}

#[test]
fn a_comment_between_m98_and_p_is_no_file_name() {
    for control in FIVE {
        let text = if control == "centroid" {
            format!("O9100\n{SUB}{HEAD}M98 (drill) P9100\nM30\n")
        } else {
            format!("{HEAD}M98 (drill) P9\nM30\nO9\n{SUB}")
        };
        let o = run(control, &text, None);
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{control}");
        // Without a number it is still a call of a file, or of nothing.
        let o = run(control, &format!("{HEAD}M98 (drill)\nM30\n"), None);
        assert_eq!(errors(&o), [("subprogram", 6)], "{control}");
    }
    let o = run(
        "tormach",
        &format!("{HEAD}M98 (drill) O9\nM30\nO9\n{SUB}"),
        None,
    );
    assert_eq!(errors(&o), []);
}

#[test]
fn label_0_is_called_on_pathpilot_only() {
    for (call, label) in [("O0", "o0 sub"), ("P0", "o0 sub"), ("P0", "O0")] {
        let text = format!("{HEAD}G1 Z0.\nM98 {call}\nM30\n{label}\n{SUB}");
        let o = run("tormach", &text, None);
        assert_eq!(errors(&o), [], "{call} {label}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), -1.0, "{call} {label}");
    }
    for control in ["linuxcnc", "fanuc", "haas"] {
        let o = run(control, &format!("{HEAD}M98 P0\nM30\nO0\n{SUB}"), None);
        assert_eq!(errors(&o), [("subprogram", 6)], "{control}");
    }
}
