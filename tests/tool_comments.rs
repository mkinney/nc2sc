//! Several comments of one tool (#54, the reviews of #57): the tool takes its shape from its
//! comments only when every one of them says the same tool, and an angle is assumed only when they
//! all name a drill or a spot drill with no angle. Provenance: our own programs and checks.

mod common;

use common::{config, h};
use gcode_sim::tools::{self, AssumedAngles};
use gcode_sim::{Config, Outcome};

const USUAL: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: Some(90.0),
};

/// T8, described by `comments` in the header, makes one hole at X0 Y0 down to Z-10 with `cycle`.
fn program(comments: &[&str], cycle: &str) -> String {
    let header = comments.join("\n");
    format!(
        "{header}\nG21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\n{cycle} X0 Y0 Z-10 R1 F100\nG80\nM30\n"
    )
}

fn cfg(assumed: AssumedAngles, table: &str) -> Config {
    Config {
        tools: tools::parse_table(table).unwrap(),
        assumed,
        ..config("linuxcnc")
    }
}

fn run(comments: &[&str], cycle: &str, c: &Config) -> Outcome {
    gcode_sim::run(&program(comments, cycle), "comments.nc", None, c).unwrap()
}

fn count(o: &Outcome, rule: &str) -> usize {
    o.report.issues.iter().filter(|i| i.rule == rule).count()
}

/// T8 has no shape: an error that names each comment, nothing assumed, and no hole.
fn disagree(comments: &[&str], cycle: &str, assumed: AssumedAngles) {
    for order in [comments.to_vec(), comments.iter().rev().copied().collect()] {
        let o = run(&order, cycle, &cfg(assumed, ""));
        let said: Vec<&str> = (o.report.issues.iter())
            .filter(|i| i.rule == "tool-comments-disagree")
            .map(|i| i.text.as_str())
            .collect();
        assert_eq!(said.len(), 1, "{order:?}: {:?}", o.report.issues);
        assert!(said[0].starts_with("T8: "), "{}", said[0]);
        for c in &order {
            let shown = c.replace('\t', " ");
            assert!(said[0].contains(&shown), "{} does not name {c}", said[0]);
        }
        assert!(o.report.errors >= 1);
        assert_eq!(count(&o, "assumed-angle"), 0, "{order:?}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{order:?}: T8 cut a hole");
        // The tools list wins over every comment.
        let named = run(&order, cycle, &cfg(assumed, "8 drill 6 angle=118"));
        assert_eq!(named.report.errors, 0, "{:?}", named.report.issues);
        assert!(h(&named.dexel, 0.05, 0.05) < -9.9);
    }
}

#[test]
fn a_tap_comment_and_a_drill_comment_give_no_tool() {
    // The review of 958b8ec, finding 2: before, the tap comment was dropped and the drill took
    // the assumed angle, so the tap cut its own hole and passed.
    disagree(
        &["(T8 M6 tap - TAP D6)", "(T8 drill - DRILL D6)"],
        "G84",
        USUAL,
    );
}

#[test]
fn an_invalid_angle_beside_a_drill_without_one_gives_no_tool() {
    // Finding 2, its second case: `180deg` is not a valid angle, so that comment cannot be read.
    disagree(
        &["(T8 180deg drill - DRILL D6)", "(T8 drill - DRILL D6)"],
        "G81",
        USUAL,
    );
}

#[test]
fn a_spot_drill_and_a_drill_with_its_angle_give_no_tool() {
    // Finding 5: both assumptions on, and one comment gives its angle.
    let both = ["(T8 spot drill - DRILL D6)", "(T8 135deg drill - DRILL D6)"];
    disagree(&both, "G81", USUAL);
    let given = [
        "(T8 spot drill 90deg - DRILL D6)",
        "(T8 90deg drill - DRILL D6)",
    ];
    disagree(&given, "G81", USUAL);
}

#[test]
fn comments_that_differ_on_angle_or_diameter_give_no_tool() {
    let none_and_given = ["(T8 drill - DRILL D6)", "(T8 118deg drill - DRILL D6)"];
    let drill_135 = AssumedAngles {
        drill: Some(135.0),
        ..USUAL
    };
    disagree(&none_and_given, "G81", drill_135);
    disagree(&none_and_given, "G81", AssumedAngles::default());
    let angles = [
        "(T8 118deg drill - DRILL D6)",
        "(T8 135deg drill - DRILL D6)",
    ];
    disagree(&angles, "G81", USUAL);
    disagree(
        &["(T8 drill - DRILL D6)", "(T8 drill - DRILL D5)"],
        "G81",
        USUAL,
    );
    disagree(
        &["(T8 drill - DRILL D6)", "(T8 135° drill - DRILL D6)"],
        "G81",
        USUAL,
    );
}

#[test]
fn the_same_comment_repeated_is_one_tool() {
    let c = "(T8 T8 6mm drill - DRILL D6)";
    let o = run(&[c, c, c], "G81", &cfg(USUAL, ""));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert_eq!(count(&o, "assumed-angle"), 1);
    assert_eq!(o.report.run.tools[&8], "program comment line 1");
    assert!(h(&o.dexel, 0.05, 0.05) < -9.9);
    // The same with its angle given: nothing is assumed.
    let given = "(T8 T8 6mm 118deg drill - DRILL D6)";
    let o = run(&[given, given], "G81", &cfg(USUAL, ""));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert_eq!(count(&o, "assumed-angle"), 0);
}

#[test]
fn a_comment_that_cannot_be_read_alone_is_no_tool_as_before() {
    for c in ["(T8 180deg drill - DRILL D6)", "(T8 M6 tap - TAP D6)"] {
        let o = run(&[c, c], "G81", &cfg(USUAL, ""));
        assert_eq!(count(&o, "tool-unknown"), 1, "{c}");
        assert_eq!(count(&o, "tool-comments-disagree"), 0, "{c}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0);
    }
}

#[test]
fn the_review_of_dbba8eb_findings_1_and_2_fail_as_on_main() {
    for c in [
        "(T8 drill - DRILL-TAP D6)",
        "(T8 M6x1-6H - DRILL D6)",
        "(T8 drill - DRILL D6 180deg)",
    ] {
        let o = run(&[c], "G84", &cfg(USUAL, ""));
        assert_eq!(count(&o, "tool-unknown"), 1, "{c}: {:?}", o.report.issues);
        assert!(o.report.run.assumed_angles.is_empty(), "{c}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{c}");
    }
}

#[test]
fn comments_that_differ_below_the_rounding_disagree_in_every_order() {
    // The review of dbba8eb, finding 3: 6, 5.9999991 and 6.0000009 mm.
    let d = [
        "(T8 drill - DRILL D6)",
        "(T8 drill - DRILL D5.9999991)",
        "(T8 drill - DRILL D6.0000009)",
    ];
    for first in 0..3 {
        let order = [d[first], d[(first + 1) % 3], d[(first + 2) % 3]];
        let o = run(&order, "G81", &cfg(USUAL, ""));
        assert_eq!(count(&o, "tool-comments-disagree"), 1, "{order:?}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{order:?}");
    }
}

#[test]
fn a_comment_that_names_the_tool_in_any_spacing_or_case_stops_the_assumption() {
    // The review of 2254e22, finding 1: `( T8 M6 tap - TAP D6)` was not read as a comment of T8,
    // so the drill comment took the assumed angle and the program passed.
    for other in [
        "( T8 M6 tap - TAP D6)",
        "(  T8 M6 tap - TAP D6 )",
        "(t8 m6 tap - tap d6)",
        "(T 8 M6 tap - TAP D6)",
        "(T08 M6 tap - TAP D6)",
        "(T8: M6 tap - TAP D6)",
        "(T8 M6 tap)",
        "(TOOL 8 M6 tap)",
        "(\tT8\tM6 tap)",
    ] {
        disagree(&[other, "(T8 drill - DRILL D6)"], "G81", USUAL);
    }
    // A comment that names another tool, names T8 only later (a post's operation header, as in
    // part 4), or names none, changes nothing.
    for other in [
        "( T9 M6 tap - TAP D6)",
        "(T80 tap)",
        "(TAP D6)",
        "(DEPTH 8)",
        "(OPERATION: 14 Drill T8 deep - DRILL - G54)",
    ] {
        let o = run(&[other, "(T8 drill - DRILL D6)"], "G81", &cfg(USUAL, ""));
        assert_eq!(o.report.errors, 0, "{other}: {:?}", o.report.issues);
        assert_eq!(count(&o, "assumed-angle"), 1, "{other}");
    }
}

#[test]
fn a_size_or_unit_that_disagrees_with_d_assumes_nothing() {
    // The review of 2254e22, finding 2: `(T8 6in drill - DRILL D6)` in G21 was cut as a 6 mm drill.
    for c in [
        "(T8 6in drill - DRILL D6)",
        "(T8 6 in drill - DRILL D6)",
        "(T8 6 inch drill - DRILL D6)",
        "(T8 6\" drill - DRILL D6)",
        "(T8 6.4 drill - DRILL D6)",
    ] {
        let o = run(&[c], "G81", &cfg(USUAL, ""));
        assert_eq!(count(&o, "tool-unknown"), 1, "{c}: {:?}", o.report.issues);
        assert!(o.report.run.assumed_angles.is_empty(), "{c}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{c}");
    }
    for c in [
        "(T8 6mm drill - DRILL D6)",
        "(T8 6 mm drill - DRILL D6)",
        "(T8 6 drill - DRILL D6)",
        "(T8 0.25in drill - DRILL D6.35)",
        "(T8 1/4\" drill - DRILL D6.35)",
    ] {
        let o = run(&[c], "G81", &cfg(USUAL, ""));
        assert_eq!(o.report.errors, 0, "{c}: {:?}", o.report.issues);
        assert_eq!(o.report.run.assumed_angles.len(), 1, "{c}");
        assert!(h(&o.dexel, 0.05, 0.05) < -9.9, "{c}");
    }
}

#[test]
fn a_tool_number_in_any_written_form_or_a_tapping_comment_stops_the_assumption() {
    // The review of d080822, finding 1: `TOOL8` and `T8M6` were not read as T8, so the drill
    // comment took the assumed angle. The forms themselves: `src/tool_names.rs`.
    for other in [
        "(TOOL8 M6 tap - TAP D6)",
        "(T8M6 tap - TAP D6)",
        "(Tool No. 08 tap)",
        "(T#8 M6)",
        "(M6 tap T8)",
        "(TAP D6 TOOL 8)",
        "(T8 thread M6x1)",
        "(OPERATION: 9 Tap T8 - TAP - G54)",
    ] {
        disagree(&[other, "(T8 drill - DRILL D6)"], "G81", USUAL);
    }
    // Part 4's operation headers name the tool and no tap or thread: the drill takes its angle.
    for other in [
        "(OPERATION: 13 Spot T8 - DRILL - G54)",
        "(M6 tap T80)",
        "(M6 tap T18)",
    ] {
        let o = run(&[other, "(T8 drill - DRILL D6)"], "G81", &cfg(USUAL, ""));
        assert_eq!(o.report.errors, 0, "{other}: {:?}", o.report.issues);
        assert_eq!(count(&o, "assumed-angle"), 1, "{other}");
    }
}

#[test]
fn a_fraction_agrees_with_one_d_only() {
    // The review of d080822, finding 2: 3/2 took both D1 and D2. Half away from zero: D2.
    let o = run(&["(T8 3/2 drill - DRILL D1)"], "G81", &cfg(USUAL, ""));
    assert_eq!(count(&o, "tool-unknown"), 1, "{:?}", o.report.issues);
    assert!(o.report.run.assumed_angles.is_empty());
    let o = run(&["(T8 3/2 drill - DRILL D2)"], "G81", &cfg(USUAL, ""));
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert_eq!(o.report.run.assumed_angles.len(), 1);
}

#[test]
fn a_tool_with_an_assumed_angle_in_the_tools_list_is_reported() {
    // The review of d080822, finding 3: a tool made by `tools::from_comment` with an assumed angle
    // and given in `Config::tools` cut with no warning.
    let t = tools::from_comment("(T8 drill - DRILL D6)", 1, 1.0, &USUAL).unwrap();
    assert_eq!(t.assumed, Some("drill"));
    let mut c = cfg(AssumedAngles::default(), "");
    c.tools.insert(8, t);
    let o = run(&[], "G81", &c);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert_eq!(o.report.run.assumed_angles.len(), 1);
    assert_eq!(o.report.run.assumed_angles[0].tool, 8);
    assert_eq!(count(&o, "assumed-angle"), 1);
    assert!(h(&o.dexel, 0.05, 0.05) < -9.9);
}

#[test]
fn the_review_of_1feda37_findings_1_to_3_assume_nothing() {
    // Finding 1: main read these as T8, and 1feda37 did not, so the drill took its angle.
    for other in ["(T/8 tap)", "(T\t8 tap)", "(-T8 tap)", "(TOOL/8 tap)"] {
        disagree(&[other, "(T8 drill - DRILL D6)"], "G81", USUAL);
    }
    // Findings 2 and 3: 1.4999995 is not D2, and 309 places are too many to compare.
    let long = format!("(T8 118/1 drill - DRILL D6.{})", "0".repeat(309));
    for c in ["(T8 2999999/2000000 drill - DRILL D2)", long.as_str()] {
        let o = run(&[c], "G81", &cfg(USUAL, ""));
        assert_eq!(count(&o, "tool-unknown"), 1, "{c}: {:?}", o.report.issues);
        assert!(o.report.run.assumed_angles.is_empty(), "{c}");
        assert_eq!(h(&o.dexel, 0.05, 0.05), 0.0, "{c}");
    }
}

// The tapping codes of each control: tests/tapping_lock.rs.
