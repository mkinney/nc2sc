//! The review of 7526efb (#62): main's `assumed-angle-tapping` is kept whatever the reader of #62
//! makes of the comments, a comment of every kind that the lexer skips is read by the same rule,
//! and a tool of `Config::tools` is under its own number. Each test failed at 7526efb, but
//! `a_comment_after_a_semicolon_gives_no_tool`, which holds what 7526efb already did.
//! Provenance: our own programs and checks.

mod common;

use common::config;
use gcode_sim::tools::{self, AssumedAngles};
use gcode_sim::{Config, Outcome, StockSpec};

const DRILL_118: AssumedAngles = AssumedAngles {
    drill: Some(118.0),
    spot: None,
};

fn cfg(control: &str) -> Config {
    Config {
        stock: StockSpec::Size([20.0, 20.0, 15.0]),
        tools: Default::default(),
        assumed: DRILL_118,
        ..config(control)
    }
}

fn run(program: &str, cfg: &Config) -> Outcome {
    gcode_sim::run(program, "review.nc", None, cfg).unwrap()
}

fn count(o: &Outcome, rule: &str) -> usize {
    o.report.issues.iter().filter(|i| i.rule == rule).count()
}

#[test]
fn main_s_tapping_refusal_stays_when_the_new_grammar_reads_the_comment_apart() {
    // Finding 1, as the review ran it: main refuses `3/2` with D1 for a tool that taps (main read
    // it as a plain drill); 7526efb did not read it as one, so the tapping check never ran.
    for comment in [
        "(T8 3/2 drill - DRILL D1)",
        "(T8 3/2 spot drill - DRILL D1)",
    ] {
        for before in ["", "G0 X0 Y0 Z5\n"] {
            for cycle in ["G84", "G84 X0 Y0 Z-5 R1 F100", "G74 X0 Y0 Z-5 R1 F100"] {
                let program = format!("{comment}\nG21 G90 G17\nT8 M6\n{before}{cycle}\nG80\nM30\n");
                let c = Config {
                    assumed: AssumedAngles {
                        drill: Some(118.0),
                        spot: Some(90.0),
                    },
                    ..cfg("linuxcnc")
                };
                let o = run(&program, &c);
                let at = format!("{comment} {before:?}{cycle}");
                assert_eq!(
                    count(&o, "assumed-angle-tapping"),
                    1,
                    "{at}: {:?}",
                    o.report.issues
                );
                assert!(o.report.run.assumed_angles.is_empty(), "{at}");
            }
        }
    }
}

#[test]
fn the_programs_that_7526efb_passed_and_main_refused_are_refused() {
    // Found by running both builds on programs that main refuses: each passed at 7526efb.
    let tap = "T8 M6\nG84\nG80\nM30\n";
    let programs = [
        format!("G20\n(T8 3/2 drill - DRILL D1)\nG21 G90 G17\n{tap}"),
        format!("; note (T8 3/2 drill - DRILL D1)\nG21 G90 G17\n{tap}"),
        format!("(T8 1/8in drill - DRILL D3.17)\nG21 G90 G17\n{tap}"),
        format!("%\n/(T8 3/2 drill - DRILL D1)\nG21 G90 G17\n{tap}%\n"),
        "(T0 3/2 drill - DRILL D1)\nG21 G90 G17\nT0 M6\nG84\nG80\nM30\n".to_string(),
    ];
    for program in programs {
        let o = run(&program, &cfg("linuxcnc"));
        let n = count(&o, "assumed-angle-tapping");
        assert_eq!(n, 1, "{program}: {:?}", o.report.issues);
    }
}

#[test]
fn a_semicolon_comment_blocks_the_assumption_like_a_bracketed_one() {
    // Finding 2: `; T8 M6 tap` was not read, so T8 cut with 118 degrees.
    let cycle = "G0 X0. Y0. Z5.\nG81 X0. Y0. Z-5. R1. F100.\nG80\nM30\n";
    let others = [
        "(T8 M6 tap)",
        "; T8 M6 tap",
        ";T8 M6 tap",
        "G0 Z20 ; T8 M6 tap",
        "(note) ; T8 M6 tap",
        "; (x) T8 M6 tap",
        "(T8 M6 tap",
        "; T8 drill - DRILL D6",
        "; (OPERATION: 14 Drill T8 - DRILL - G54) T8 tap",
    ];
    for control in ["linuxcnc", "tormach", "centroid", "fanuc", "haas"] {
        for other in others {
            let program =
                format!("(T8 drill - DRILL D6)\n{other}\nG21 G90 G17\nT8 M6\nS500 M3\n{cycle}");
            let o = run(&program, &cfg(control));
            let at = format!("{control} {other}");
            assert_eq!(
                count(&o, "tool-comments-disagree"),
                1,
                "{at}: {:?}",
                o.report.issues
            );
            assert!(o.report.run.assumed_angles.is_empty(), "{at}");
        }
        // A comment after `;` that holds no tool number changes nothing.
        let program =
            format!("(T8 drill - DRILL D6)\n; depth 8\nG21 G90 G17\nT8 M6\nS500 M3\n{cycle}");
        let o = run(&program, &cfg(control));
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        assert_eq!(o.report.run.assumed_angles.len(), 1, "{control}");
    }
}

#[test]
fn a_comment_after_a_semicolon_gives_no_tool() {
    // The allow list has bracketed forms only: a tool described after `;` alone has no shape.
    let program =
        "; T8 drill - DRILL D6\nG21 G90 G17\nT8 M6\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-5 R1 F100\nG80\nM30\n";
    let o = run(program, &cfg("linuxcnc"));
    assert_eq!(count(&o, "tool-unknown"), 1, "{:?}", o.report.issues);
    assert!(o.report.run.assumed_angles.is_empty());
}

#[test]
fn a_tool_under_another_number_is_refused() {
    // Finding 3: T7 under key 8 cut as T8, and the warning named T7.
    let t7 = tools::from_comment("(T7 drill - DRILL D6)", 1, 1.0, &DRILL_118).unwrap();
    let mut c = cfg("linuxcnc");
    c.tools.insert(8, t7);
    let program = "G21 G90 G17\nT8 M6\nS500 M3\nG0 X0 Y0 Z5\nG81 X0 Y0 Z-5 R1 F100\nG80\nM30\n";
    let Err(e) = gcode_sim::run(program, "review.nc", None, &c) else {
        panic!("a tool under another number was taken");
    };
    assert!(e.contains("given as T8 is tool T7"), "{e}");
    // Under its own number, the tool and every report name 8.
    let t8 = tools::from_comment("(T8 drill - DRILL D6)", 1, 1.0, &DRILL_118).unwrap();
    c.tools.insert(8, t8);
    let o = run(program, &c);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let tools: Vec<u32> = o.report.run.assumed_angles.iter().map(|a| a.tool).collect();
    assert_eq!(tools, [8]);
    let warning = o
        .report
        .issues
        .iter()
        .find(|i| i.rule == "assumed-angle")
        .unwrap();
    assert!(warning.text.contains("T8"), "{}", warning.text);
}
