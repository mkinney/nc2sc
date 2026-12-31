//! A differential test against main (12c97b0, before #62): a table of programs, comment forms times
//! comment kinds and controls times a move before the cycle or none times cycles times the
//! drill-angle option, with main's outcome of each as data. An error on main is an error here,
//! unless main's only error is the missing angle of the drill (`tool-unknown`) and every comment
//! that holds the tool's number is on the allow list (`gcode_sim::plain_drill`). Main's
//! `assumed-angle-tapping` is reported here too. A pass of main for a shapeless tool in a G84
//! that moves nothing is `tool-unknown` here (#63), and a tap read from its comment passes there
//! (#59). Provenance: our own programs; main's outcomes from
//! `print_outcomes` run on a build of 12c97b0.

mod common;

use common::config;
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, Outcome};

#[path = "main_differential_data.rs"]
mod data;

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

/// The cycles of T8, one hole at X0 Y0; the last is a G84 alone, which moves nothing (the review
/// of 1967730, finding 1). With no move before it and no comment, T8 has no shape and makes no
/// move: main passed it, and it is `tool-unknown` here (#63).
const CYCLES: &[&str] = &[
    "G81 X0 Y0 Z-5 R1 F100",
    "G83 X0 Y0 Z-5 R1 Q2 F100",
    "G84 X0 Y0 Z-5 R1 F100",
    "G74 X0 Y0 Z-5 R1 F100",
    "G84",
];

/// Before the cycle: a move to the hole, or nothing (the review of 7526efb, finding 1: the move
/// that this test always made hid a tapping error of main).
const BEFORE: &[&str] = &["G0 X0 Y0 Z5\n", ""];

/// How the comments after the first are written, and the control (the review of 7526efb, finding
/// 2): in brackets on LinuxCNC, and after `;` on each control whose manual gives `;` comments
/// (LinuxCNC Documentation 2.9.7 p.925, Tormach KB Programming - 1100MX p.4, Centroid CNC12 mill
/// manual p.237).
const KINDS: &[(&str, &str)] = &[
    ("()", "linuxcnc"),
    (";", "linuxcnc"),
    (";", "tormach"),
    (";", "centroid"),
];

/// The comment forms of T8, and whether each comment that holds 8 is on the allow list.
const FORMS: &[(&[&str], bool)] = &[
    (&[], true),
    (&["(T8 drill - DRILL D6)"], true),
    (&["(T8 T8 spot drill - DRILL D6)"], true),
    (
        &[
            "(T8 T8 6mm drill - DRILL D6)",
            "(T8 T8 6mm drill - DRILL D6)",
        ],
        true,
    ),
    (
        &[
            "(T8 drill - DRILL D6)",
            "(OPERATION: 14 Drill T8 deep - DRILL - G54)",
        ],
        true,
    ),
    (
        &[
            "(T8 drill - DRILL D6)",
            "(OPERATION: 13 Spot T8 - DRILL - G54)",
        ],
        true,
    ),
    (&["(T8 drill - DRILL D6)", "(DEPTH 8)"], true),
    (&["(T8 drill - DRILL D6)", "(T80 tap)"], true),
    (&["(T8 drill - DRILL D6)", "(M6 tap T18)"], true),
    // The review of 1967730, findings 1 and 2.
    (&["(T8 drill - DRILL D6)", "(M6 tap T8)"], false),
    (&["(T8 drill - DRILL D6)", "(OPERATION: M6x1-6H T8)"], false),
    (&["(T8 drill - DRILL D6)", "(T8 M6 tap - TAP D6)"], false),
    (&["(T8 drill - DRILL D6)", "( T8 tap)"], false),
    (&["(T8 drill - DRILL D6)", "(T/8 tap)"], false),
    (&["(T8 drill - DRILL D6)", "(TOOL8 tap)"], false),
    (&["(T8 drill - DRILL D6)", "(T8M6 tap)"], false),
    (&["(T8 drill - DRILL D6)", "(Tool No. 8 tap)"], false),
    (&["(T8 drill - DRILL D6)", "(TAP D6 TOOL 8)"], false),
    (&["(T8 drill - DRILL D6)", "(T8 1/4-20 UNC)"], false),
    (
        &[
            "(T8 drill - DRILL D6)",
            "(OPERATION: 13 1/4-20 T8 - DRILL - G54)",
        ],
        false,
    ),
    (
        &["(T8 drill - DRILL D6)", "(OPERATION: 9 Tap T8 - TAP - G54)"],
        false,
    ),
    (
        &[
            "(T8 drill - DRILL D6)",
            "(OPERATION: 14 Drill T8 M6x1-6H - DRILL - G54)",
        ],
        false,
    ),
    (
        &[
            "(T8 drill - DRILL D6)",
            "(OPERATION: 14 Drill T8 118 - DRILL - G54)",
        ],
        false,
    ),
    (&["(T8 drill - DRILL D6)", "(T8 drill - DRILL D5)"], false),
    (
        &["(T8 drill - DRILL D6)", "(T8 118deg drill - DRILL D6)"],
        false,
    ),
    (&["(T8 118deg drill - DRILL D6)"], false),
    (&["(T8 M6x1-6H - DRILL D6)"], false),
    (&["(T8 M6x1 tap - TAP D6)"], false),
    (&["(T8 6mm flat - FLAT END MILL D6)", "(M6 tap T8)"], false),
    // The review of 7526efb, finding 1: fractions that main and the grammar of #62 read apart.
    (&["(T8 3/2 drill - DRILL D1)"], false),
    (&["(T8 3/2 drill - DRILL D2)"], true),
    (&["(T8 3/2 spot drill - DRILL D1)"], false),
    (
        &["(T8 3/2 drill - DRILL D1)", "(T8 drill - DRILL D1)"],
        false,
    ),
    (
        &["(T8 drill - DRILL D2)", "(T8 3/2 drill - DRILL D2)"],
        true,
    ),
    // Thread sizes in the name of a drill.
    (&["(T8 1/4-20 drill - DRILL D6)"], false),
    (&["(T8 M6x1 drill - DRILL D5)"], false),
    (&["(T8 M6 drill - DRILL D6)"], false),
    (&["(T8 #10-32 drill - DRILL D4)"], false),
    (&["(T8 drill - DRILL D5)", "(T8 M6x1 tap)"], false),
    // The review of 7526efb, finding 2: `(T8 M6 tap)`, after `;` in the `;` kinds.
    (&["(T8 drill - DRILL D6)", "(T8 M6 tap)"], false),
];

/// The comments of a form in a kind: after the first, each is written after `;` in the `;` kind.
fn written(comments: &[&str], kind: &str) -> Vec<String> {
    let semi = |c: &str| format!("; {}", &c[1..c.len() - 1]);
    let each = comments.iter().enumerate();
    each.map(|(i, c)| match (i, kind) {
        (1.., ";") => semi(c),
        _ => c.to_string(),
    })
    .collect()
}

fn program(comments: &[String], before: &str, cycle: &str) -> String {
    let header = comments.join("\n");
    format!("{header}\nG21 G90 G17\nT8 M6\nS500 M3\n{before}{cycle}\nG80\nM30\n")
}

fn run(comments: &[String], control: &str, before: &str, cycle: &str, a: AssumedAngles) -> Outcome {
    let cfg = Config {
        assumed: a,
        resolution: 0.5,
        ..config(control)
    };
    let text = program(comments, before, cycle);
    gcode_sim::run(&text, "differential.nc", None, &cfg).unwrap()
}

/// `P`: no error; `U`: the only errors are `tool-unknown`; `T`: an error is
/// `assumed-angle-tapping`; `E`: another error. The error of the bare `G84` itself (#98) is left
/// out: main has none, and it says nothing about the tool, which this test is about.
fn outcome(o: &Outcome) -> char {
    let errors: Vec<_> = (o.report.issues.iter())
        .filter(|i| i.severity == gcode_sim::issue::Severity::Error && i.rule != "cycle-no-axis")
        .collect();
    if errors.is_empty() {
        'P'
    } else if errors.iter().any(|i| i.rule == "assumed-angle-tapping") {
        'T'
    } else if errors.iter().all(|i| i.rule == "tool-unknown") {
        'U'
    } else {
        'E'
    }
}

/// The outcomes of every form and kind, form after form: for each move before the cycle, each
/// cycle, without then with the angles (118 and 90).
fn outcomes() -> Vec<String> {
    let mut out = Vec::new();
    for (comments, _) in FORMS {
        for &(kind, control) in KINDS {
            let c = written(comments, kind);
            let each = BEFORE
                .iter()
                .flat_map(|b| CYCLES.iter().map(move |cy| (b, cy)));
            let row = each.flat_map(|(b, cy)| {
                [AssumedAngles::default(), USUAL].map(|a| outcome(&run(&c, control, b, cy, a)))
            });
            out.push(row.collect());
        }
    }
    out
}

#[test]
#[ignore = "by hand: prints the outcomes of this build, to write the data from main's build"]
fn print_outcomes() {
    for o in outcomes() {
        println!("    \"{o}\",");
    }
}

/// Whether a comment holds tool 8, by the reader of #62.
fn holds_8(comment: &str) -> bool {
    gcode_sim::tool_names::tool_numbers(comment).contains(&8)
}

#[test]
fn an_error_on_main_is_an_error_here_unless_only_the_angle_was_missing() {
    assert_eq!(data::MAIN.len(), FORMS.len() * KINDS.len());
    let here = outcomes();
    let mut wrong = Vec::new();
    for (i, (comments, allowed)) in FORMS.iter().enumerate() {
        for (k, &(kind, control)) in KINDS.iter().enumerate() {
            let row = i * KINDS.len() + k;
            let c = written(comments, kind);
            // A comment after `;` is never on the allow list (main did not read it).
            let allowed = *allowed && (kind != ";" || !c.iter().skip(1).any(|c| holds_8(c)));
            let main: Vec<char> = data::MAIN[row].chars().collect();
            let now: Vec<char> = here[row].chars().collect();
            let each = BEFORE
                .iter()
                .flat_map(|b| CYCLES.iter().map(move |cy| (b, cy)));
            for (j, (before, cycle)) in each.enumerate() {
                for (a, angles) in ["off", "on"].iter().enumerate() {
                    let (m, h) = (main[2 * j + a], now[2 * j + a]);
                    let at = format!(
                        "{c:?} {control} {before:?}{cycle} angles {angles}: main {m}, here {h}"
                    );
                    // The one change allowed: the missing angle of an allowed drill, assumed.
                    let assumed = m == 'U' && allowed && *angles == "on";
                    // A tap whose comment gives its thread has a shape now (#59), so a G84 alone,
                    // which moves nothing, passes as with that tap in the tools list. A G84 that
                    // goes into the uncut stock stays an error.
                    let tap = *comments == ["(T8 M6x1 tap - TAP D6)"] && *cycle == "G84";
                    if m != 'P' && h == 'P' && !assumed && !tap {
                        wrong.push(at.clone());
                    }
                    // Main's tapping refusal stays, whatever the reader of #62 makes of it.
                    if m == 'T' && h != 'T' {
                        wrong.push(format!("{at}: assumed-angle-tapping lost"));
                    }
                    // With the angles, a comment after `;` passes no more than in brackets (main
                    // did not read `;`, so main's data cannot say it: the review of 7526efb,
                    // finding 2).
                    let bracketed = here[i * KINDS.len()].chars().nth(2 * j + a);
                    let on = *angles == "on";
                    if on && kind == ";" && h == 'P' && bracketed != Some('P') {
                        wrong.push(format!("{at}: passes after `;` only"));
                    }
                    // A shapeless tool in a cycle that moves nothing is an error now (#63), the
                    // one change from main for comments on the allow list.
                    let no_move = before.is_empty() && *cycle == "G84";
                    if no_move && comments.is_empty() && h != 'U' {
                        wrong.push(format!("{at}: no comment, no move, not tool-unknown (#63)"));
                    }
                    // Comments on the allow list change nothing from main.
                    // PathPilot has no G74 on a mill, so it is an error there now (#103).
                    let no_g74 = control == "tormach" && cycle.starts_with("G74") && h == 'E';
                    if allowed && m != h && !(no_move && m == 'P' && h == 'U') && !no_g74 {
                        wrong.push(format!("{at}: allowed"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
