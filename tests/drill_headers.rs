//! Operation headers of a plain drill with any work offset, and a message that names the comment
//! that is not understood (#66). Provenance: our own programs and checks.

mod common;

use common::{config, h};
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, Outcome};

/// The program of #66: T8 with a plain drill comment and `others`, one hole down to Z-5.
fn run(control: &str, others: &[&str]) -> Outcome {
    let program = format!(
        "(T8 drill - DRILL D6)\nG21 G90 G17\n{}\nT8 M6\nS1000 M3\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-5. R2. F100.\nG80\nM30\n",
        others.join("\n")
    );
    let cfg = Config {
        tools: Default::default(),
        assumed: AssumedAngles {
            drill: Some(118.0),
            spot: None,
        },
        ..config(control)
    };
    gcode_sim::run(&program, "header.nc", None, &cfg).unwrap()
}

/// The one `tool-comments-disagree` message; T8 cuts nothing.
fn refused(others: &[&str]) -> String {
    let o = run("linuxcnc", others);
    let texts: Vec<&str> = (o.report.issues.iter())
        .filter(|i| i.rule == "tool-comments-disagree")
        .map(|i| i.text.as_str())
        .collect();
    assert_eq!(texts.len(), 1, "{others:?}: {:?}", o.report.issues);
    assert!(o.report.run.assumed_angles.is_empty(), "{others:?}");
    assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{others:?}: T8 cut a hole");
    texts[0].to_string()
}

#[test]
fn a_header_with_any_work_offset_lets_a_plain_drill_take_its_angle() {
    // `G55` failed with `tool-comments-disagree` before #66.
    for (control, offset) in [
        ("linuxcnc", "G54"),
        ("linuxcnc", "G55"),
        ("linuxcnc", "G59.3"),
        ("tormach", "G54.1 P10"),
        ("fanuc", "G59"),
        ("haas", "G154 P99"),
        ("centroid", "G54 P12"),
    ] {
        let header = format!("(OPERATION: 13 Drill T8 - DRILL - {offset})");
        let o = run(control, &[&header]);
        let issues = &o.report.issues;
        assert_eq!(o.report.errors, 0, "{control} {header}: {issues:?}");
        assert_eq!(o.report.run.assumed_angles.len(), 1, "{control} {header}");
        assert!(h(&o.dexel, 0.05, 0.05) < -4.9, "{control} {header}");
    }
}

#[test]
fn a_header_that_is_not_a_plain_drill_still_assumes_nothing() {
    for header in [
        "(OPERATION: 13 Tap T8 - DRILL - G55)",
        "(OPERATION: 13 Drill T8 - TAP - G55)",
        "(OPERATION: 13 M6x1-6H T8 - DRILL - G154 P2)",
        "(OPERATION: 13 Drill T8 118 - DRILL - G55)",
        "(OPERATION: 13 Drill T8 - DRILL - G55 M6x1)",
        "(OPERATION: 13 Drill T8 - DRILL - G154 P100)",
    ] {
        assert!(refused(&[header]).contains(header), "{header}");
    }
}

#[test]
fn the_message_names_the_comment_that_is_not_understood() {
    let odd = "(OPERATION: 13 Drill T8 - DRILL - G53)";
    let text = refused(&[odd]);
    let cannot = format!("T8: gcode-sim cannot tell what tool this comment means: line 3 `{odd}`.");
    assert!(text.starts_with(&cannot), "{text}");
    assert!(
        text.contains("does not use what it can read: line 1 `(T8 drill - DRILL D6)`."),
        "{text}"
    );
    assert!(!text.contains("do not all say the same tool"), "{text}");
    assert!(text.contains("Give T8 in the tools list."), "{text}");
}

#[test]
fn comments_that_name_two_tools_still_say_that_they_differ() {
    // Two sizes, with and without a comment that is not understood.
    let other = "(T8 drill - DRILL D7)";
    for others in [vec![other], vec![other, "(M6 tap T8)"]] {
        let text = refused(&others);
        assert!(
            text.starts_with("T8: the program's comments do not all say the same tool"),
            "{text}"
        );
        for c in others {
            assert!(text.contains(c), "{text}");
        }
    }
}
