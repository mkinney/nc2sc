//! The review of 1967730 (#62): an angle is assumed only when every comment that holds the tool's
//! number is on the allow list (`gcode_sim::plain_drill`), no finding of main is lost, and the
//! messages stay small. Each test is a reproduction of the review and failed at 1967730.
//! Provenance: our own programs and checks.

mod common;

use common::{config, h};
use gcode_sim::sim::MAX_DISAGREE;
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, Outcome, StockSpec};

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

fn run(program: &str, cfg: &Config) -> Outcome {
    gcode_sim::run(program, "review.nc", None, cfg).unwrap()
}

fn texts<'a>(o: &'a Outcome, rule: &str) -> Vec<&'a str> {
    (o.report.issues.iter())
        .filter(|i| i.rule == rule)
        .map(|i| i.text.as_str())
        .collect()
}

#[test]
fn a_tapping_tool_with_a_comment_that_disagrees_is_still_refused_for_tapping() {
    // Finding 1, as the review ran it: main fails with `assumed-angle-tapping`; 1967730 passed,
    // as the disagreement took the place of the tapping check and then, with no move, vanished.
    let program = "(T8 drill - DRILL D6)\n(M6 tap T8)\nG21 G90 G17\nT8 M6\nG84\nG80\nM30\n";
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 15.0]),
        tools: Default::default(),
        assumed: AssumedAngles {
            drill: Some(118.0),
            spot: None,
        },
        ..config("linuxcnc")
    };
    let o = run(program, &cfg);
    assert!(o.report.errors > 0, "{:?}", o.report.issues);
    let tapping = texts(&o, "assumed-angle-tapping");
    assert_eq!(tapping.len(), 1, "{:?}", o.report.issues);
    assert!(tapping[0].starts_with("T8 is used in a tapping cycle (G84, line 5)"));
    // Both findings hold, and both are reported, with no move of T8.
    let disagree = texts(&o, "tool-comments-disagree");
    assert_eq!(disagree.len(), 1, "{:?}", o.report.issues);
    assert!(disagree[0].contains("`(M6 tap T8)`"), "{}", disagree[0]);
    assert!(o.report.run.assumed_angles.is_empty());
}

#[test]
fn a_thread_with_a_tolerance_in_an_operation_header_assumes_nothing() {
    // Finding 2: the thread parser of 1967730 did not know `-6H`, so the header was not counted
    // and T8 took 118 degrees. Now the header is not on the allow list, so nothing is assumed.
    for header in [
        "(OPERATION: M6x1-6H T8)",
        "(OPERATION: 13 M6x1-6H T8 - DRILL - G54)",
        "(OPERATION: 13 Drill T8 M8x1.25-6H - DRILL - G54)",
        "(T8 M6x1-6H)",
    ] {
        let program = format!(
            "(T8 drill - DRILL D6)\n{header}\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-5 R1 F100\nG80\nM30\n"
        );
        let cfg = Config {
            tools: Default::default(),
            assumed: USUAL,
            ..config("linuxcnc")
        };
        let o = run(&program, &cfg);
        assert!(o.report.errors > 0, "{header}: {:?}", o.report.issues);
        assert!(o.report.run.assumed_angles.is_empty(), "{header}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{header}: T8 cut a hole");
    }
}

/// `(tap T1 ... Tn)`, then a plain drill comment and a cycle for each tool: the bytes of every
/// message of the report.
fn message_bytes(n: u32) -> (usize, Outcome) {
    let numbers: Vec<String> = (1..=n).map(|t| format!("T{t}")).collect();
    let mut program = format!("(tap {})\n", numbers.join(" "));
    for t in 1..=n {
        program.push_str(&format!("(T{t} drill - DRILL D6)\n"));
    }
    program.push_str("G21 G90 G17\nS500 M3\n");
    for t in 1..=n {
        program.push_str(&format!(
            "T{t} M6\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-1 R1 F100\nG80\n"
        ));
    }
    program.push_str("M30\n");
    let cfg = Config {
        tools: Default::default(),
        assumed: USUAL,
        ..config("linuxcnc")
    };
    let o = run(&program, &cfg);
    let bytes = o.report.issues.iter().map(|i| i.text.len()).sum();
    (bytes, o)
}

#[test]
fn the_messages_grow_linearly_with_the_tools() {
    // Finding 3: each message of 1967730 quoted the whole `(tap T1 ... T3000)` for each tool, so
    // the messages grew with the square of the tools (9 times the bytes for 3 times the tools).
    let (small, _) = message_bytes(1000);
    let (large, o) = message_bytes(3000);
    assert!(
        large < 4 * small,
        "{small} bytes for 1000 tools, {large} for 3000"
    );
    assert!(large < 100 * 3000, "{large} bytes for 3000 tools");
    // The cap does not change the outcome: every tool is an error, the rest on one line.
    let disagree = texts(&o, "tool-comments-disagree");
    assert_eq!(disagree.len(), MAX_DISAGREE + 1);
    let rest = 3000 - MAX_DISAGREE;
    assert!(disagree[MAX_DISAGREE].starts_with(&format!("and {rest} more tools")));
    assert!(disagree[MAX_DISAGREE].ends_with(", T3000."));
    assert!(o.report.errors > MAX_DISAGREE);
    assert!(o.report.run.assumed_angles.is_empty());
    // Each quote is cut to 80 characters.
    let numbers: Vec<String> = (1..=3000).map(|t| format!("T{t}")).collect();
    let cut: String = format!("(tap {})", numbers.join(" "))
        .chars()
        .take(80)
        .collect();
    assert!(
        disagree[0].contains(&format!("`{cut}...`")),
        "{}",
        disagree[0]
    );
}
