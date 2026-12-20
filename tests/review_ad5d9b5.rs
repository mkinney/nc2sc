//! The reviews of ad5d9b5 and 3c30801 (#62): a `;` comment is read whole, with the brackets in it, so a tool
//! number beside a bracket is not hidden. Provenance: our own programs and checks.

mod common;

use common::config;
use gcode_sim::tools::{self, AssumedAngles};
use gcode_sim::{Config, StockSpec};

/// The errors of a T8 drill program with this extra comment line, as the review ran it.
fn errors(comment: &str) -> Vec<String> {
    let program = format!(
        "(T8 drill - DRILL D6)\n{comment}\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-5 R1 F100\nG80\nM30\n"
    );
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 10.0]),
        tools: Default::default(),
        assumed: AssumedAngles {
            drill: Some(118.0),
            spot: None,
        },
        ..config("linuxcnc")
    };
    let o = gcode_sim::run(&program, "review.nc", None, &cfg).unwrap();
    (o.report.issues.iter())
        .filter(|i| i.rule == "tool-comments-disagree")
        .map(|i| i.text.clone())
        .collect()
}

#[test]
fn a_bracket_in_a_semicolon_comment_hides_no_tool_number() {
    for comment in [
        "; TAP(M6)T8",
        "; T8(M6)1.0 pitch tap",
        "; (M6)T8",
        "; tap (T8 drill - DRILL D6)",
        "; tap (M6 T8",
    ] {
        assert_eq!(errors(comment).len(), 1, "{comment}");
    }
}

#[test]
fn a_semicolon_comment_about_another_tool_blocks_nothing() {
    for comment in ["; TAP(M6)T80", "; T18(M6) tap", "; roughing (first side)"] {
        assert_eq!(errors(comment).len(), 0, "{comment}");
    }
}

#[test]
fn the_warning_does_not_say_that_the_program_gives_no_angle() {
    // The review of 3c30801: the tools list has T8 with an assumed angle and wins over the
    // program's comment, which does give one.
    let drill = AssumedAngles {
        drill: Some(118.0),
        spot: None,
    };
    let t8 = tools::from_comment("(T8 drill - DRILL D6)", 1, 1.0, &drill).unwrap();
    let program = "(T8 135deg drill - DRILL D6)\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-5 R1 F100\nG80\nM30\n";
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 10.0]),
        tools: [(8, t8)].into(),
        ..config("linuxcnc")
    };
    let o = gcode_sim::run(program, "review.nc", None, &cfg).unwrap();
    let said: Vec<&str> = (o.report.issues.iter())
        .filter(|i| i.rule == "assumed-angle")
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(said.len(), 1, "{:?}", o.report.issues);
    assert!(said[0].contains("drill 118 degrees: T8"), "{}", said[0]);
    assert!(!said[0].contains("gives none"), "{}", said[0]);
}
