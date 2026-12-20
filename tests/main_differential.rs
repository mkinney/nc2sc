//! A differential test against main (12c97b0, before #62): a table of programs, comment forms times
//! cycles times the drill-angle option, with main's outcome of each as data. An error on main is
//! an error here, unless main's only error is the missing angle of the drill (`tool-unknown`) and
//! every comment that holds the tool's number is on the allow list (`gcode_sim::plain_drill`).
//! And a program passes here only where main passes, or where the angle is assumed under that
//! rule. Provenance: our own programs; main's outcomes from `print_outcomes` run at 12c97b0.

mod common;

use common::config;
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, Outcome};

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

/// The cycles of T8, one hole at X0 Y0; the last is a G84 alone, which moves nothing (the review
/// of 1967730, finding 1).
const CYCLES: &[&str] = &[
    "G81 X0 Y0 Z-5 R1 F100",
    "G83 X0 Y0 Z-5 R1 Q2 F100",
    "G84 X0 Y0 Z-5 R1 F100",
    "G74 X0 Y0 Z-5 R1 F100",
    "G84",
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
    (&["(T8 3/2 drill - DRILL D1)"], false),
    (&["(T8 6mm flat - FLAT END MILL D6)", "(M6 tap T8)"], false),
];

/// Main's outcome of each form, two letters for each cycle of [`CYCLES`]: without, then with the
/// angles (118 and 90). `P`: no error; `U`: the only errors are `tool-unknown`; `E`: another error.
const MAIN: &[&str] = &[
    "UUUUUUUUUU",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    // The review of 1967730, findings 1 and 2: main passed G81 and G83 (the second comment was
    // not read), and failed each tapping cycle.
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "EEEEEEEEEE",
    "EEEEEEEEEE",
    "EEEEEEEEEE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "EEEEEEEEEE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "UPUPUEUEUE",
    "EEEEEEEEEE",
    "EEEEEEEEEE",
    "PPPPPPPPPP",
    "UUUUUUUUUU",
    "UUUUUUUUUU",
    "UPUPUEUEUE",
    "PPPPPPPPPP",
];

fn program(comments: &[&str], cycle: &str) -> String {
    let header = comments.join("\n");
    format!("{header}\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\n{cycle}\nG80\nM30\n")
}

fn run(comments: &[&str], cycle: &str, assumed: AssumedAngles) -> Outcome {
    let cfg = Config {
        assumed,
        ..config("linuxcnc")
    };
    gcode_sim::run(&program(comments, cycle), "differential.nc", None, &cfg).unwrap()
}

/// `P`, `U` or `E` (see [`MAIN`]).
fn outcome(o: &Outcome) -> char {
    let mut errors =
        (o.report.issues.iter()).filter(|i| i.severity == gcode_sim::issue::Severity::Error);
    match (o.report.errors, errors.all(|i| i.rule == "tool-unknown")) {
        (0, _) => 'P',
        (_, true) => 'U',
        _ => 'E',
    }
}

/// The outcomes of every form, in the order of [`MAIN`].
fn outcomes() -> Vec<String> {
    (FORMS.iter())
        .map(|(comments, _)| {
            let each = CYCLES.iter().flat_map(|c| {
                [AssumedAngles::default(), USUAL].map(|a| outcome(&run(comments, c, a)))
            });
            each.collect()
        })
        .collect()
}

#[test]
#[ignore = "prints the outcomes of this build, to write MAIN from main's build"]
fn print_outcomes() {
    for (o, (comments, _)) in outcomes().iter().zip(FORMS) {
        println!("    \"{o}\", // {comments:?}");
    }
}

#[test]
fn an_error_on_main_is_an_error_here_unless_only_the_angle_was_missing() {
    assert_eq!(MAIN.len(), FORMS.len());
    let here = outcomes();
    let mut wrong = Vec::new();
    for (i, (comments, allowed)) in FORMS.iter().enumerate() {
        let (main, now): (Vec<char>, Vec<char>) =
            (MAIN[i].chars().collect(), here[i].chars().collect());
        for (j, cycle) in CYCLES.iter().enumerate() {
            for (k, angles) in ["off", "on"].iter().enumerate() {
                let (m, h) = (main[2 * j + k], now[2 * j + k]);
                // The one change allowed: the missing angle of an allowed drill, assumed.
                let assumed = m == 'U' && *allowed && *angles == "on";
                if m != 'P' && h == 'P' && !assumed {
                    wrong.push(format!(
                        "{comments:?} {cycle} angles {angles}: main {m}, here {h}"
                    ));
                }
                // Comments on the allow list change nothing from main.
                if *allowed && m != h {
                    wrong.push(format!(
                        "{comments:?} {cycle} angles {angles}: allowed, main {m}, here {h}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
