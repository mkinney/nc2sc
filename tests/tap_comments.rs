//! A tap that only a comment names (#59): the cases of the issue, and what stops the reading.
//! Provenance: our own programs; the first five are those of the issue.

mod common;

use common::config;
use gcode_sim::dexel::Stock;
use gcode_sim::issue::Severity;
use gcode_sim::tools::{self, AssumedAngles, Shape};
use gcode_sim::{Config, Outcome, StockSpec};

const TAP: &str = "(T8 M6x1 tap - TAP D6)\n";
const START: &str = "G21 G90 G17\n";
/// T7 drills at X0 Y0 to Z-15, then T8 comes in.
const HOLE: &str = "T7 M6\nS2000 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-15 R1 F100\nG80\n";
const COME: &str = "T8 M6\nS300 M3\nG0 X0 Y0 Z5\n";

fn cfg(size: [f64; 3]) -> Config {
    let [x, y, z] = size;
    Config {
        stock: StockSpec::Box(Stock {
            min: [-x / 2.0, -y / 2.0, -z],
            max: [x / 2.0, y / 2.0, 0.0],
        }),
        tools: Default::default(),
        ..config("linuxcnc")
    }
}

fn run(text: &str) -> Outcome {
    gcode_sim::run(text, "tap.nc", None, &cfg([40.0, 40.0, 20.0])).unwrap()
}

/// `comments`, a 5 mm hole, then T8 taps it to Z-10 at `feed` (S300).
fn tapped(comments: &str, feed: &str) -> String {
    format!(
        "(T7 118deg drill - DRILL D5)\n{comments}{START}{HOLE}{COME}G84 X0 Y0 Z-10 R1 F{feed}\nG80\nM30\n"
    )
}

fn errors(o: &Outcome) -> Vec<&'static str> {
    let mut rules: Vec<_> = (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.rule)
        .collect();
    rules.dedup();
    rules
}

#[test]
fn a_tap_in_its_hole_is_a_warning_that_the_thread_is_not_shown() {
    let o = run(&tapped(TAP, "300"));
    assert!(o.report.pass, "{:?}", o.report.issues);
    let warned = |r: &str| o.report.issues.iter().any(|i| i.rule == r);
    assert!(warned("thread-not-shown"));
    let t = &o.report.run.threads[0];
    assert_eq!((t.tool, t.diameter_mm), (Some(8), Some(6.0)));
    // The pitch of the comment is the tool's: F100 at S300 is not 1 mm for each turn.
    assert_eq!(errors(&run(&tapped(TAP, "100"))), ["thread-pitch"]);
}

#[test]
fn a_tap_into_uncut_metal_stays_an_error() {
    let o = run(&format!(
        "{TAP}{START}{COME}G84 X0 Y0 Z-10 R1 F300\nG80\nM30\n"
    ));
    assert_eq!(errors(&o), ["thread-hole"]);
}

#[test]
fn case_1_small_feed_steps_into_solid_stock() {
    let steps = "G1 Z-0.0005\n".repeat(40);
    let o = run(&format!(
        "{TAP}{START}T8 M6\nS300 M3\nG0 X0 Y0 Z1\nG1 Z0 F100\nG91\n{steps}G90\nG1 Z5\nM30\n"
    ));
    assert_eq!(errors(&o), ["tap-no-cycle"]);
}

#[test]
fn case_2_a_thread_that_does_not_match_the_diameter() {
    let text = tapped("(T8 M3x0.5 tap - TAP D6)\n", "150").replace("DRILL D5", "DRILL D3");
    assert_eq!(errors(&run(&text)), ["tool-unknown"]);
}

#[test]
fn case_3_a_tap_on_the_edge_of_the_stock() {
    let text = format!(
        "{TAP}{START}T8 M6\nS300 M3\nG0 X12.6 Y0 Z5\nG84 X12.6 Y0 Z-10 R1 F300\nG80\nM30\n"
    );
    let o = gcode_sim::run(&text, "tap.nc", None, &cfg([20.0, 20.0, 15.0])).unwrap();
    assert_eq!(errors(&o), ["thread-hole"]);
}

#[test]
fn case_4_a_tap_that_its_comment_calls_a_drill() {
    for (name, rule) in [
        ("cutter", "tool-unknown"),
        ("drill", "assumed-angle-tapping"),
    ] {
        let c = Config {
            assumed: AssumedAngles {
                drill: Some(118.0),
                spot: None,
            },
            ..cfg([40.0, 40.0, 20.0])
        };
        let text =
            format!("(T8 {name} - DRILL D6)\n{START}{COME}G84 X0 Y0 Z-10 R1 F300\nG80\nM30\n");
        let o = gcode_sim::run(&text, "tap.nc", None, &c).unwrap();
        assert_eq!(errors(&o), [rule]);
    }
}

#[test]
fn case_5_the_way_through_the_air_of_a_pocket_is_no_error() {
    let o = run(&format!(
        "(T1 flat - FLAT END MILL D10)\n(T7 118deg drill - DRILL D5)\n{TAP}{START}T1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-3 F100\nG0 Z5\n{HOLE}{COME}G1 Z-2.5 F100\nG1 Z-12\nG1 Z5\nM30\n"
    ).replace("R1 F100", "R-2 F100"));
    // Line 17 is the way down in the air. Then the tap feeds into metal with no tapping cycle.
    assert_eq!(errors(&o), ["tap-no-cycle"]);
    assert!(
        o.report.issues.iter().all(|i| i.line != 17),
        "{:?}",
        o.report.issues
    );
}

#[test]
fn another_comment_that_holds_the_number_must_be_understood() {
    let good = [
        "(OPERATION: 16 Rigid tap T8 - DRILL - G54)\n",
        "(OPERATION: 16 M6x1 tap T8 - TAP - G54)\n",
        TAP,
    ];
    for other in good {
        let o = run(&tapped(&format!("{TAP}{other}"), "300"));
        assert!(o.report.pass, "{other}: {:?}", o.report.issues);
    }
    for other in [
        "(T8 is M8x1.25)",
        "(OPERATION: 16 M8x1.25 tap T8 - TAP - G54)",
        "; T8 LH tap",
        "(T8 M6x0.75 tap - TAP D6)",
        "(T8 drill - DRILL D6)",
        "(T8 118deg drill - DRILL D6)",
    ] {
        for text in [format!("{TAP}{other}\n"), format!("{other}\n{TAP}")] {
            let o = run(&tapped(&text, "300"));
            assert_eq!(errors(&o), ["tool-comments-disagree"], "{other}");
        }
    }
}

#[test]
fn an_inch_thread_and_the_tools_list() {
    let (n, said) = tools::read_comment("(T51 T51 1/4-20 tap - TAP D0.25)", 25.4).unwrap();
    let t = said.tool(n, 1, &AssumedAngles::default()).unwrap();
    assert_eq!((t.number, t.diameter), (51, 6.35));
    assert!(matches!(t.shape, Shape::Tap(p) if (p - 1.27).abs() < 1e-12));
    // The tools list wins over the comment, as for every tool.
    let mut c = cfg([40.0, 40.0, 20.0]);
    c.tools = tools::parse_table("8 tap 6 pitch=0.75").unwrap();
    let o = gcode_sim::run(&tapped(TAP, "300"), "tap.nc", None, &c).unwrap();
    assert!(errors(&o).contains(&"thread-pitch"));
}
