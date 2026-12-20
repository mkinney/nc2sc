//! A tap never turns an error into a warning or a pass (#54, the review of #57): no evidence of a
//! hole is an error; a tap's move to the side is checked with its full diameter; a tap that cuts
//! its thread keeps the checks of every cut (spindle, rapid); a tap with no metal around it cuts no
//! thread; tool comments that disagree are not chosen between. Provenance: our own programs.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::tools::{self, AssumedAngles};
use gcode_sim::{Config, Outcome, StockSpec};

const TAP: &str = "(T8 T8 M6x1 tap - TAP D6)\n";

fn cfg(table: &str) -> Config {
    Config {
        tools: tools::parse_table(table).unwrap(),
        ..config("linuxcnc")
    }
}

fn run(program: &str, c: &Config) -> Outcome {
    gcode_sim::run(program, "tap.nc", None, c).unwrap()
}

/// The 5 mm drill (T1) 12 mm deep at X0 Y0, then the M6x1 tap (tap drill 5 mm) with `tap` after
/// `spindle`.
fn drilled_then(spindle: &str, tap: &str) -> String {
    format!(
        "{TAP}G21 G90 G17
T1 M6
S2000 M3
G0 X0 Y0 Z5
G81 X0 Y0 Z-12 R1 F100
G80
T8 M6
{spindle}
G0 X0 Y0 Z5
{tap}
M30
"
    )
}

const G84: &str = "G84 X0 Y0 Z-10 R1 F300\nG80";

fn rules(o: &Outcome, sev: Severity) -> Vec<(&'static str, usize)> {
    let of = o.report.issues.iter().filter(|i| i.severity == sev);
    of.map(|i| (i.rule, i.line)).collect()
}

fn text(o: &Outcome, rule: &str) -> String {
    let i = o.report.issues.iter().find(|i| i.rule == rule);
    i.map_or(String::new(), |i| i.text.clone())
}

#[test]
fn a_tap_with_no_hole_is_an_error_on_a_coarse_grid_too() {
    let table = "units mm\n1 drill 5 angle=118\n";
    let coarse = Config {
        stock: StockSpec::Size([40.0, 40.0, 20.0]),
        resolution: 2.0,
        ..cfg(table)
    };
    let no_hole = format!("{TAP}G21 G90\nT8 M6\nS300 M3\nG0 X0 Y0 Z5\n{G84}\nM30\n");
    let o = run(&no_hole, &coarse);
    assert!(!o.report.pass);
    assert_eq!(rules(&o, Severity::Error), [("tap-into-metal", 6)]);
    assert!(text(&o, "tap-into-metal").contains("too coarse to tell"));
    // A hole drilled on that grid is no evidence either: no column centre is near the axis.
    let o = run(&drilled_then("S300 M3", G84), &coarse);
    assert!(text(&o, "tap-into-metal").contains("too coarse to tell"));
    // At 0.1 mm the same hole is seen.
    let fine = run(&drilled_then("S300 M3", G84), &cfg(table));
    assert_eq!(fine.report.errors, 0, "{:?}", fine.report.issues);
}

#[test]
fn a_tap_moving_to_the_side_or_up_and_to_the_side_through_metal_is_an_error() {
    let table = "units mm\n1 drill 5 angle=118\n";
    // Down at feed, then a rapid up and to the side through uncut metal.
    let p = drilled_then("S300 M3", "G1 Z-10 F300\nG0 X10 Z-9\nG0 Z5");
    let o = run(&p, &cfg(table));
    assert!(
        rules(&o, Severity::Error).contains(&("tap-into-metal", 12)),
        "{:?}",
        o.report.issues
    );
    // A small move to the side inside its own hole cuts into the thread: an error too.
    let o = run(
        &drilled_then("S300 M3", "G1 Z-10 F300\nG1 X0.3\nG1 Z5"),
        &cfg(table),
    );
    assert!(rules(&o, Severity::Error).contains(&("tap-into-metal", 12)));
    // Straight down and straight up again is only the thread.
    let o = run(&drilled_then("S300 M3", "G1 Z-10 F300\nG1 Z5"), &cfg(table));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert!(!text(&o, "thread-not-shown").is_empty());
}

#[test]
fn a_tap_keeps_the_spindle_and_rapid_checks_of_every_cut() {
    let table = "units mm\n1 drill 5 angle=118\n";
    let o = run(&drilled_then("M5", G84), &cfg(table));
    assert_eq!(
        rules(&o, Severity::Error),
        [("cut-spindle-off", 11), ("cut-spindle-off", 11)]
    );
    assert_eq!(o.report.run.cut_with_spindle_off, 2);
    assert!(text(&o, "thread-not-shown").is_empty());
    // A rapid down into the hole cuts the thread at rapid.
    let o = run(&drilled_then("S300 M3", "G0 Z-10\nG1 Z5 F300"), &cfg(table));
    assert_eq!(rules(&o, Severity::Error), [("rapid-into-stock", 11)]);
    assert_eq!(o.report.run.rapid_into_stock, 1);
    // So does a rapid back out of it.
    let o = run(&drilled_then("S300 M3", "G1 Z-10 F300\nG0 Z5"), &cfg(table));
    assert_eq!(rules(&o, Severity::Error), [("rapid-into-stock", 12)]);
    // A rapid into uncut metal: both the tap and the rapid are reported.
    let o = run(
        &drilled_then("S300 M3", "G0 X8\nG0 Z-10\nG0 Z5"),
        &cfg(table),
    );
    let e = rules(&o, Severity::Error);
    assert!(
        e.contains(&("tap-into-metal", 12)) && e.contains(&("rapid-into-stock", 12)),
        "{e:?}"
    );
}

#[test]
fn a_tap_with_no_metal_within_its_diameter_cuts_no_thread() {
    // An 8 mm hole is larger than the M6 tap: no thread is cut.
    let o = run(
        &drilled_then("S300 M3", G84),
        &cfg("units mm\n1 drill 8 angle=118\n"),
    );
    assert_eq!(rules(&o, Severity::Error), [("tap-cuts-nothing", 11)]);
    assert!(text(&o, "tap-cuts-nothing").contains("larger than the tap"));
}

/// Two comments of T1, a 5 mm drill to Z-11.2, then the M6x1 tap to Z-10 (#57 review, 4).
fn two_comments(a: &str, b: &str) -> String {
    format!(
        "{TAP}{a}\n{b}\nG21 G90 G17\nT1 M6\nS2000 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-11.2 R1 F100\nG80\nT8 M6\nS300 M3\nG0 X0 Y0 Z5\n{G84}\nM30\n"
    )
}

fn assumed(drill: f64) -> Config {
    Config {
        assumed: AssumedAngles {
            drill: Some(drill),
            spot: Some(90.0),
        },
        ..cfg("")
    }
}

#[test]
fn an_angle_given_in_any_comment_wins_over_an_assumed_one() {
    let (none, given) = ("(T1 drill - DRILL D5)", "(T1 118deg drill - DRILL D5)");
    for p in [two_comments(none, given), two_comments(given, none)] {
        // With 135 degrees the cone would reach the tap; with the 118 the program gives it does not.
        let o = run(&p, &assumed(135.0));
        assert_eq!(rules(&o, Severity::Error), [("tap-into-metal", 13)], "{p}");
        assert!(text(&o, "assumed-angle").is_empty());
    }
}

#[test]
fn comments_that_disagree_give_no_tool_and_say_so() {
    let cases = [
        (
            "(T1 118deg drill - DRILL D5)",
            "(T1 135deg drill - DRILL D5)",
        ),
        ("(T1 drill - DRILL D5)", "(T1 drill - DRILL D5.5)"),
        ("(T1 drill - DRILL D5)", "(T1 spot drill - DRILL D5)"),
        ("(T1 drill - DRILL D5)", "(T1 flat - FLAT END MILL D5)"),
        // An angle that is not read is no license to assume one, in either order.
        ("(T1 135° drill - DRILL D5)", "(T1 drill - DRILL D5)"),
        ("(T1 drill - DRILL D5)", "(T1 135 deg drill - DRILL D5)"),
    ];
    for (a, b) in cases {
        let o = run(&two_comments(a, b), &assumed(118.0));
        let e = rules(&o, Severity::Error);
        assert!(e.contains(&("tool-comments-disagree", 0)), "{a} {b}: {e:?}");
        let t = text(&o, "tool-comments-disagree");
        assert!(t.contains("line 2") && t.contains("line 3"), "{t}");
        // A tool table entry settles it.
        let table = Config {
            tools: tools::parse_table("units mm\n1 drill 5 angle=135\n").unwrap(),
            ..assumed(118.0)
        };
        assert_eq!(run(&two_comments(a, b), &table).report.errors, 0);
    }
}
