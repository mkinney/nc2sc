//! Macro variables whose value no page settles, or that nothing in the program uses (#10): the angle
//! of FANUC polar coordinates, the local variables of PathPilot when an M98 runs again, and the
//! value that an O-word subroutine gives back. Our own short programs.

mod common;

use common::{rules, run};
use gcode_sim::Outcome;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";

fn ends(o: &Outcome) -> Vec<[f64; 3]> {
    o.program.moves.iter().map(|m| m.to).collect()
}

/// The run fails with a `macro` error on that line, and its text has `why`.
fn refused(o: &Outcome, line: usize, why: &str) {
    let mut found = o.report.issues.iter();
    let there = found.any(|i| i.rule == "macro" && i.line == line && i.text.contains(why));
    assert!(there && !o.report.pass, "{line}: {:?}", o.report.issues);
}

/// No page read for FANUC gives the step of the angle under G16 (B-64694EN-2/01 p.32 and p.33 say
/// only that the second axis is the angle).
#[test]
fn a_polar_angle_with_more_than_three_decimals_is_refused() {
    let go = |unit: &str, body: &str| {
        let text = format!(
            "{unit} G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z1.\n{body}G15\nG0 X0. Y0. Z2.\nM30\n"
        );
        run("fanuc", &text, None)
    };
    for unit in ["G20", "G21"] {
        for (body, line) in [
            ("G16\nG1 X20. Y[30.0006] F100\n", 6),
            ("G16\n#1=30.0006\nG1 X20. Y#1 F100\n", 7),
            ("G16 G1 X20. Y[30.0006] F100\n", 5),
            ("G16\nG81 X20. Y[100./3.] Z-1. R1. F100\nG80\n", 6),
        ] {
            refused(&go(unit, body), line, "polar coordinates");
        }
        // Three decimals are the same with each step, and the radius is a length.
        let with = go(unit, "G16\n#1=60.25\nG1 X[40./2.] Y[#1/2] F100\n");
        let written = go(unit, "G16\nG1 X20. Y30.125 F100\n");
        assert_eq!(with.report.errors, 0, "{unit}: {:?}", with.report.issues);
        assert_eq!(ends(&with), ends(&written), "{unit}");
    }
    // Without G16, and in the block of its G15, the Y is a length.
    for body in ["G1 X1. Y[1.00006] F9\n", "G16\nG15 G1 X1. Y[1.00006] F9\n"] {
        let o = go("G20", body);
        assert!(!rules(&o).iter().any(|r| r.0 == "macro"), "{body}");
    }
}

#[test]
fn pathpilot_locals_have_no_value_when_an_m98_runs_again() {
    let text = |calls: &str| {
        format!("O1\n{HEAD}#31=31\n{calls}\nG0 Z5.\nM30\nO100\nG1 X##31 F100\n#1=5.\n#31=1\nM99\n")
    };
    // The second run would take the #1 of the first one.
    refused(&run("tormach", &text("M98 P100 L2"), None), 11, "#1 ");
    refused(
        &run("tormach", &text("M98 P100\nM98 P100"), None),
        12,
        "#1 ",
    );
    // The other variables go on, and so do all of them where a page says it.
    let text =
        format!("O1\n{HEAD}#V=0.\nM98 P100 L3\nG0 Z5.\nM30\nO100\n#V=[#V-1.]\nG1 Z#V F100\nM99\n");
    for (control, v) in [("tormach", "31"), ("linuxcnc", "1"), ("fanuc", "1")] {
        let o = run(control, &text.replace("#V", &format!("#{v}")), None);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let z: Vec<f64> = ends(&o).iter().map(|to| to[2]).collect();
        assert!(z.ends_with(&[-1.0, -2.0, -3.0, 5.0]), "{control}: {z:?}");
    }
}

#[test]
fn a_value_that_a_subroutine_gives_back_must_be_known() {
    for control in ["linuxcnc", "tormach"] {
        let go = |end: &str| {
            let text = format!("o9 sub\nG1 X#1 F100\n{end}\n{HEAD}o9 call [1.]\nG0 Z5.\nM2\n");
            run(control, &text, None)
        };
        for (value, why) in [
            ("#5221", "system variable"),
            ("#7", "no value"),
            ("#<depth>", "a parameter with a name"),
        ] {
            refused(&go(&format!("o9 endsub [{value}]")), 3, why);
            refused(&go(&format!("o9 return [{value}]\no9 endsub")), 3, why);
        }
        // Its own #1 is known there, and a plain end gives nothing back.
        for end in ["o9 endsub [#1]", "o9 endsub [2.5]", "o9 endsub"] {
            let o = go(end);
            assert_eq!(o.report.errors, 0, "{control} {end}: {:?}", o.report.issues);
        }
    }
}

/// `/M98 P50`: with the block delete switch on, #100 keeps its old value (#116 has the warning).
#[test]
fn a_call_that_may_be_skipped_and_sets_a_variable_is_reported() {
    let body = "#100=-1.\n/M98 P50\nG1 Z#100 F100\nG0 Z5.\nM30\nO50\n#100=-5.\nM99\n";
    let o = run("fanuc", &format!("O1\n{HEAD}{body}"), None);
    assert!(rules(&o).contains(&("block-skip", 7)), "{:?}", rules(&o));
}

/// Before variables were read, each such line was an error: a wrong value must not pass now.
#[test]
fn a_feed_or_speed_from_a_variable_with_a_wrong_sign_is_refused() {
    for control in ["linuxcnc", "tormach", "fanuc", "haas", "centroid"] {
        let go = |body: &str| run(control, &format!("{HEAD}{body}\nG0 Z5.\nM30\n"), None);
        for value in ["-100.", "0"] {
            refused(&go(&format!("#1={value}\nG1 X5. F#1")), 6, "the feed F");
        }
        refused(&go("#1=-500.\nS#1 M3"), 6, "the speed S");
        let o = go("#1=100.\n#2=5000.\nS#2 M3\nG1 X5. F#1");
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
    }
}
