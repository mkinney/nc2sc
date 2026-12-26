//! Under which block delete switch a variable was set (#195): it is known in the lines that the same
//! switch skips, and not outside them. Each right program is run with the switch off, and once more
//! without its `/` lines, as with the switch on. Our own short programs.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::{Issue, Severity};

const HEAD: &str = "O1\nG21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const M98: [&str; 4] = ["linuxcnc", "tormach", "fanuc", "haas"];
const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "haas", "centroid"];

/// O50 cuts one pass deeper than the last one.
const DOWN: &str = "O50\n#100=[#100-1.]\nG1 Z#100 F100\nG1 X5.\nG0 Z5.\nX0.\nM99\n";
const SET: &str = "O50\n#100=-5.\nM99\n";
/// O60 cuts at #100, and O50 sets it.
const CUT: &str = "O60\nG1 Z#100 F100\nG0 Z5.\nM99\nO50\n#100=-5.\nM99\n";

fn program(body: &str, below: &str) -> String {
    format!("{HEAD}{body}G0 Z5.\nM30\n{below}")
}

/// The program as the control runs it with the switch on. The lines keep their numbers.
fn switch_on(text: &str) -> String {
    let line = |l: &str| if l.starts_with('/') { "" } else { l }.to_string() + "\n";
    text.lines().map(line).collect()
}

fn lowest(o: &Outcome) -> f64 {
    let z = o.program.moves.iter().map(|m| m.to[2]);
    z.fold(f64::INFINITY, f64::min)
}

/// Right in both positions: the lowest Z with the switch off, and with it on.
fn right(control: &str, text: &str, off: f64, on: f64) {
    let o = run(control, &switch_on(text), None);
    assert!(o.report.pass, "{control}: {:?}\n{text}", o.report.issues);
    assert_eq!(lowest(&o), on, "{control}\n{text}");
    let o = run(control, text, None);
    assert!(o.report.pass, "{control}: {:?}\n{text}", o.report.issues);
    assert_eq!(lowest(&o), off, "{control}\n{text}");
    let warned = o.report.issues.iter().any(|i| i.rule == "block-skip");
    assert!(warned, "{control}\n{text}");
}

/// With the switch on the line cuts another part, or has no value: a `macro` error there.
fn wrong(control: &str, text: &str, line: usize) {
    let o = run(control, text, None);
    let issues = &o.report.issues;
    let why = "in a call that starts with /";
    let there = |i: &Issue| i.rule == "macro" && i.line == line && i.text.contains(why);
    let found = issues.iter().any(there) && !o.report.pass;
    assert!(found, "{control}: {issues:?}\n{text}");
}

/// The body, what stands below the M30, and the lowest Z with the switch off and on.
const RIGHT: &[(&str, &str, f64, f64)] = &[
    // The optional depth passes of #195.
    ("#100=0.\n/M98 P50\n/M98 P50\n/M98 P50\n", DOWN, -3., 5.),
    ("#100=0.\nM98 P50\n/M98 P50\n/M98 P50\n", DOWN, -3., -1.),
    ("#100=0.\n/M98 P50 L3\n/M98 P50\n", DOWN, -4., 5.),
    ("/M98 P50\n/G1 Z#100 F100\n", SET, -5., 5.),
    ("#100=-1.\n/M98 P50\n/G1 Z#100 F100\n", SET, -5., 5.),
    ("/M98 P50\n/M98 P60\n", CUT, -5., 5.),
    ("/M98 P50\n/M98 P60 L2\n#100=-2.\nM98 P60\n", CUT, -5., -2.),
    // A call in a call, with a `/` on the one, on the other or on both.
    (
        "#100=0.\nM98 P60\n",
        "O60\n/M98 P50\n/M98 P50\nM99\nO50\n#100=[#100-1.]\nG1 Z#100 F100\nM99\n",
        -2.,
        5.,
    ),
    (
        "#100=0.\nM98 P60 L3\n",
        "O60\n/M98 P50\nM99\nO50\n#100=[#100-1.]\nG1 Z#100 F100\nM99\n",
        -3.,
        5.,
    ),
    (
        "#100=0.\n/M98 P60\n/M98 P60\n",
        "O60\nM98 P50\nG1 Z#100 F100\nM99\nO50\n#100=[#100-1.]\nM99\n",
        -2.,
        5.,
    ),
    (
        "#100=0.\n/M98 P60\n",
        "O60\n/M98 P50\nG1 Z[#100-1.] F100\nM99\nO50\n#100=[#100-1.]\nM99\n",
        -2.,
        5.,
    ),
    // Known outside too: set there, or the old value is back.
    ("/M98 P50\n#100=-1.\nG1 Z#100 F100\n", SET, -1., -1.),
    (
        "#100=-1.\n/M98 P50\n/#100=-1.\nG1 Z#100 F100\n",
        SET,
        -1.,
        -1.,
    ),
    // The line itself sets it.
    ("/#100=-2.\n/G1 Z#100 F100\n", "", -2., 5.),
    ("#100=-1.\n/#100=-1.\nG1 Z#100 F100\n", "", -1., -1.),
    ("#100=0.\n/#100=[#100-1.]\n/M98 P50\n", DOWN, -2., 5.),
    ("/N5 #100=-2.\n/N6 G1 Z#100 F100\n", "", -2., 5.),
    ("/#100=-2.\n/#101=[#100-1.]\n/G1 Z#101 F100\n", "", -3., 5.),
    (
        "#101=-1.\n/#100=-2.\nG1 Z#101 F100\n/G1 Z#100\n",
        "",
        -2.,
        -1.,
    ),
    (
        "#100=-1.\n/#100=[#100-1.]\n/#100=[#100+1.]\nG1 Z#100 F100\n",
        "",
        -1.,
        -1.,
    ),
];

/// The body, what stands below, and the line of the use that has two values.
const WRONG: &[(&str, &str, usize)] = &[
    ("#100=0.\n/M98 P50\n/M98 P50\nG1 Z#100 F100\n", DOWN, 9),
    ("#100=0.\n/M98 P50\nM98 P50\n", DOWN, 12),
    ("#100=-1.\n/M98 P50\nG1 Z#100 F100\n", SET, 8),
    ("/M98 P50\nG1 Z#100 F100\n", SET, 7),
    ("/M98 P50\n/G1 Z#100 F100\nG1 Z#100 F100\n", SET, 8),
    ("/M98 P50\n#101=#100\n/G1 Z#101 F100\n", SET, 7),
    ("#100=-1.\n/M98 P50\nM98 P60\n", CUT, 12),
    // The second run of the call reads what the first one may have set.
    (
        "#100=-1.\nM98 P60 L2\n",
        "O60\nG1 Z#100 F100\n/M98 P50\nM99\nO50\n#100=-5.\nM99\n",
        11,
    ),
    (
        "#100=-1.\nM98 P60\n",
        "O60\n/M98 P50\nG1 Z#100 F100\nM99\nO50\n#100=-5.\nM99\n",
        12,
    ),
    (
        "#100=-1.\nM98 P60\nG1 Z#100 F100\n",
        "O60\n/M98 P50\nM99\nO50\n#100=-5.\nM99\n",
        8,
    ),
    (
        "#100=-1.\n/M98 P60\nG1 Z#100 F100\n",
        "O60\nM98 P50\nM99\nO50\n#100=-5.\nM99\n",
        8,
    ),
    (
        "#100=-1.\n/M98 P60\nG1 Z#100 F100\n",
        "O60\n/M98 P50\nM99\nO50\n#100=-5.\nM99\n",
        8,
    ),
    ("#100=-1.\n/M98 P50 L2\n#100=[#100-1.]\n", DOWN, 8),
    ("#100=-1.\n/#100=-2.\nG1 Z#100 F100\n", "", 8),
    ("/#100=-2.\nG1 Z#100 F100\n", "", 7),
    ("#100=-1.\n/N5 #100=-2.\nG1 Z#100 F100\n", "", 8),
    (
        "#100=-1.\n/#100=[#100-1.]\n/G1 Z#100 F100\nG1 Z#100\n",
        "",
        9,
    ),
    // A `/` behind a comment is a switch too (the review of #192).
    ("#100=-1.\n(OPT) /M98 P50\nG1 Z#100 F100\n", SET, 8),
    // A `/2` is not the switch of a `/`, nor of a `/3`. (The line is a `word-format` error besides:
    // no fact of these controls gives it.)
    ("#100=-1.\n/2 M98 P50\n/G1 Z#100 F100\n", SET, 8),
    ("#100=-1.\n/M98 P50\n/2 M98 P60\n", CUT, 12),
    ("#100=-1.\n/2 M98 P50\n/3 M98 P60\n", CUT, 12),
];

#[test]
fn a_program_that_is_right_in_both_positions_passes() {
    for control in M98 {
        for (body, below, off, on) in RIGHT {
            right(control, &program(body, below), *off, *on);
        }
    }
}

#[test]
fn a_use_outside_the_lines_that_the_switch_skips_is_an_error() {
    for control in M98 {
        for (body, below, line) in WRONG {
            wrong(control, &program(body, below), *line);
        }
    }
}

#[test]
fn the_calls_that_only_some_controls_have_follow_the_same_rule() {
    // Haas M97.
    let sub = "N50 #100=[#100-1.]\nG1 Z#100 F100\nG0 Z5.\nM99\n";
    let twice = program("#100=0.\n/M97 P50\n/M97 P50\n", sub);
    right("haas", &twice, -2., 5.);
    wrong("haas", &program("#100=0.\n/M97 P50\nM97 P50\n", sub), 11);
    // All after a `/` is skipped (Haas workbook p.28), so this is the switch of a `/` in front.
    let text = program("(OPT) /M98 P50\n/G1 Z#100 F100\n", SET);
    assert!(run("haas", &text, None).report.pass);
    // Centroid takes O9100 to O9999 out of the program.
    let sub = DOWN.replace("O50", "O9150");
    let text = |calls: &str| format!("{sub}{}#100=0.\n{calls}G0 Z5.\nM30\n", &HEAD[3..]);
    right("centroid", &text("/M98 P9150\n/M98 P9150\n"), -2., 5.);
    wrong("centroid", &text("/M98 P9150\nM98 P9150\n"), 2);
    // The O-word call, with a value: it is read under the switch of its line.
    let sub = "o9 sub\n#100=[#100-#1]\nG1 Z#100 F100\nG0 Z5.\no9 endsub\n";
    let text = |calls: &str| format!("{sub}{}#100=0.\n#1=-1.\n{calls}M2\n", &HEAD[3..]);
    for control in ["linuxcnc", "tormach"] {
        let twice = "/o9 call [1.]\n/o9 call [2.]\n";
        right(control, &text(twice), -3., 5.);
        right(control, &text("/#2=1.\n/o9 call [#2]\n"), -1., 5.);
        // The caller has its own #1 again.
        right(control, &text(&format!("{twice}G1 Z#1 F100\n")), -3., -1.);
        wrong(control, &text("/#2=1.\no9 call [#2]\n"), 13);
        wrong(control, &text(&format!("{twice}G1 Z#100 F100\n")), 14);
    }
}

#[test]
fn a_slash_behind_a_comment_has_the_warning_too() {
    let warned = |i: &Issue| {
        i.rule == "block-skip" && i.line == 6 && matches!(i.severity, Severity::Warning)
    };
    for control in FIVE {
        let o = run(control, &program("(OPT) /G1 Z-1. F100\n", ""), None);
        assert!(o.report.issues.iter().any(warned), "{control}");
    }
}

/// `(slot) O50 #1=-2.` starts O50, as `(slot) O50` does.
#[test]
fn a_comment_before_an_o_number_with_a_setting() {
    let sub = "(slot) O50 #1=-2.\nG1 Z#1 F100\nM99\n";
    for control in ["fanuc", "haas"] {
        let o = run(control, &program("M98 P50\n", sub), None);
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
        assert_eq!(lowest(&o), -2.0, "{control}");
    }
}
