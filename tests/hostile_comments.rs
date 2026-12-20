//! Hostile tool comments (#54, the review of dbba8eb): an angle is assumed only for a comment that
//! matches the grammar of a plain drill (`gcode_sim::plain_drill`) in full. Each comment of the
//! table is one tool, T8, that makes one hole with G81 (or taps with G84); its outcome is given,
//! and the one change from main that is allowed is checked for each: a program that fails without
//! the assumed angles passes with them only when the comment is a plain drill.
//! Provenance: our own programs and checks.

mod common;

use common::{config, h};
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, Outcome};

use Expect::*;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Expect {
    /// A plain drill: the assumed angle (118 for a drill, 90 for a spot drill).
    Assumed(f64),
    /// The angle that the comment gives, read as on main.
    Given(f64),
    /// No tool, an error, as on main.
    NoTool,
}

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

const TABLE: &[(&str, Expect)] = &[
    // Part 4's two comments, as they are, and other plain drills.
    ("(T8 T8 0.201 drill - DRILL D0.201)", Assumed(118.0)),
    ("(T8 T8 1/4 spot drill - DRILL D0.25)", Assumed(90.0)),
    ("(T8 drill - DRILL D6)", Assumed(118.0)),
    (
        "(T8 T8 6mm carbide jobber drill - DRILL D6)",
        Assumed(118.0),
    ),
    ("(T8 6 mm HSS stub drill - DRILL D6)", Assumed(118.0)),
    (
        "(T8 0.25\" cobalt coated deep drill - DRILL D6.35)",
        Assumed(118.0),
    ),
    ("(T8 1/4in SPOT DRILL - DRILL D6.35)", Assumed(90.0)),
    ("(T8 spot - DRILL D6)", Assumed(90.0)),
    ("(T8 .25 drill - DRILL D.25)", Assumed(118.0)),
    // A size or a unit that does not agree with D in the program's unit (G21 here; the review of
    // 2254e22). Before, these took the assumed angle.
    ("(T8 0.25\" drill - DRILL D0.25)", NoTool),
    ("(T8 1/4in SPOT DRILL - DRILL D0.25)", NoTool),
    ("(T8 6in drill - DRILL D6)", NoTool),
    ("(T8 6 in drill - DRILL D6)", NoTool),
    ("(T8 6 inch drill - DRILL D6)", NoTool),
    ("(T8 6.4 drill - DRILL D6)", NoTool),
    // An angle given as `<N>deg` is read, as on main.
    ("(T8 T8 6mm 118deg drill - DRILL D6)", Given(118.0)),
    ("(T8 6mm 140deg carbide drill - DRILL D6)", Given(140.0)),
    ("(T8 90deg spot drill - DRILL D6)", Given(90.0)),
    ("(T8 82deg countersink - DRILL D6)", Given(82.0)),
    // Taps and threads.
    ("(T8 M6x1 tap - TAP D6)", NoTool),
    ("(T8 drill - DRILL-TAP D6)", NoTool),
    ("(T8 M6x1-6H - DRILL D6)", NoTool),
    ("(T8 1/4-20 tap drill - DRILL D6)", NoTool),
    ("(T8 #10-32 drill - DRILL D6)", NoTool),
    ("(T8 M6 drill - DRILL D6)", NoTool),
    ("(T8 1/4 UNC drill - DRILL D0.25)", NoTool),
    ("(T8 NPT 1/8 drill - DRILL D6)", NoTool),
    ("(T8 thread mill - DRILL D6)", NoTool),
    ("(T8 form tap - DRILL D6)", NoTool),
    ("(T8 tap/drill - DRILL D6)", NoTool),
    ("(T8 drill-tap - DRILL D6)", NoTool),
    ("(T8 tapered drill - DRILL D6)", NoTool),
    // Other cutters named as a drill.
    ("(T8 6mm reamer - DRILL D6)", NoTool),
    ("(T8 6H7 reamer - REAMER D6)", NoTool),
    ("(T8 countersink - DRILL D6)", NoTool),
    ("(T8 centre drill - DRILL D6)", NoTool),
    ("(T8 center drill - DRILL D6)", NoTool),
    ("(T8 chamfer drill - DRILL D6)", NoTool),
    ("(T8 step drill - DRILL D6)", NoTool),
    ("(T8 pilot drill - DRILL D6)", NoTool),
    ("(T8 deep hole drill - DRILL D6)", NoTool),
    // Angles that are not `<N>deg` in the name, in many places.
    ("(T8 drill - DRILL D6 180deg)", NoTool),
    ("(T8 drill - DRILL D6 118deg)", NoTool),
    ("(T8 135° drill - DRILL D6)", NoTool),
    ("(T8 135 deg drill - DRILL D6)", NoTool),
    ("(T8 135DEG. drill - DRILL D6)", NoTool),
    ("(T8 drill 135 - DRILL D6)", NoTool),
    ("(T8 118 drill - DRILL D6)", NoTool),
    ("(T8 6mm drill 140 point - DRILL D6)", NoTool),
    ("(T8 drill - DRILL D6 A118)", NoTool),
    ("(T8 drill - DRILL D6 R0.5)", NoTool),
    ("(T8 180deg drill - DRILL D6)", NoTool),
    // Odd sizes and odd kinds.
    ("(T8 #7 drill - DRILL D6)", NoTool),
    ("(T8 F drill - DRILL D6)", NoTool),
    ("(T8 1-1/4 drill - DRILL D6)", NoTool),
    ("(T8 Ø6 drill - DRILL D6)", NoTool),
    ("(T8 6x1 drill - DRILL D6)", NoTool),
    ("(T8 5mm drill - DRILL D6)", NoTool),
    ("(T8 1/0 drill - DRILL D6)", NoTool),
    ("(T8 drill - DRILL D-6)", NoTool),
    ("(T8 drill - DRILL D0)", NoTool),
    ("(T8 drill - DRILL D1e1)", NoTool),
    ("(T8 drill - DRILL Dinf)", NoTool),
    ("(T8 drill - drill d6)", NoTool),
    ("(T8 spot drill - SPOT DRILL D6)", NoTool),
    ("(T8 T9 drill - DRILL D6)", NoTool),
    ("(T8 drill (tap) - DRILL D6)", NoTool),
];

fn program(comment: &str, cycle: &str) -> String {
    format!(
        "{comment}\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\n{cycle} X0 Y0 Z-5 R1 F100\nG80\nM30\n"
    )
}

fn run(comment: &str, cycle: &str, assumed: AssumedAngles) -> Outcome {
    let cfg = Config {
        tools: Default::default(),
        assumed,
        ..config("linuxcnc")
    };
    gcode_sim::run(&program(comment, cycle), "hostile.nc", None, &cfg).unwrap()
}

/// What the run did with T8.
fn outcome(o: &Outcome) -> Expect {
    let assumed = &o.report.run.assumed_angles;
    if h(&o.dexel, 0.05, 0.05) > -4.9 {
        return NoTool;
    }
    match assumed.first() {
        Some(a) => Assumed(a.angle_deg),
        None => {
            // The angle of the cone: its height at 2 mm from the axis is 2 / tan(a / 2).
            let rise = h(&o.dexel, 2.0, 0.05) + 5.0;
            let a = 2.0 * (2.0 / rise).atan().to_degrees();
            Given(a)
        }
    }
}

/// The same outcome, a measured cone within 4 degrees (a 0.1 mm grid).
fn same(got: Expect, want: Expect) -> bool {
    match (got, want) {
        (Given(a), Given(b)) => (a - b).abs() < 4.0,
        _ => got == want,
    }
}

#[test]
fn every_hostile_comment_has_its_outcome() {
    assert!(TABLE.len() >= 30);
    let mut wrong = Vec::new();
    for &(comment, want) in TABLE {
        let on = run(comment, "G81", USUAL);
        let got = outcome(&on);
        let errors = on.report.errors;
        if !same(got, want) || (want == NoTool) != (errors > 0) {
            wrong.push(format!("{comment}: {got:?}, {errors} errors"));
        }
        // Without the angles (as on main), only a plain drill fails where it passes with them.
        let off = run(comment, "G81", AssumedAngles::default());
        let newly_passes = off.report.errors > 0 && errors == 0;
        if newly_passes != matches!(want, Assumed(_)) {
            wrong.push(format!(
                "{comment}: passes only with the angles: {newly_passes}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_plain_drill_that_taps_takes_no_angle_and_is_named() {
    for cycle in ["G84", "G74"] {
        let o = run("(T8 drill - DRILL D6)", cycle, USUAL);
        let tapping: Vec<&str> = (o.report.issues.iter())
            .filter(|i| i.rule == "assumed-angle-tapping")
            .map(|i| i.text.as_str())
            .collect();
        assert_eq!(tapping.len(), 1, "{cycle}: {:?}", o.report.issues);
        assert!(
            tapping[0].starts_with("T8 is used in a tapping cycle ("),
            "{}",
            tapping[0]
        );
        assert!(tapping[0].contains(cycle), "{}", tapping[0]);
        assert!(o.report.run.assumed_angles.is_empty());
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{cycle}: T8 cut a hole");
    }
}

#[test]
fn the_docs_and_the_page_name_the_words_of_the_grammar() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["docs/usage.md", "web/page/index.html"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let line = text.lines().find(|l| l.contains("jobber")).unwrap_or("");
        let words: Vec<&str> = line.split(|c: char| !c.is_ascii_alphanumeric()).collect();
        for w in gcode_sim::plain_drill::WORDS {
            assert!(words.contains(w), "{file} does not name `{w}`");
        }
    }
}
