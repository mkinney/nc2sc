//! The review of ad5d9b5 (#62): a `;` comment is read whole, with the brackets in it, so a tool
//! number beside a bracket is not hidden. Provenance: our own programs and checks.

mod common;

use common::config;
use gcode_sim::tools::AssumedAngles;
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
