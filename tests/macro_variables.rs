//! Macro variables with + - * / (#10): a program with variables cuts what the written-out one
//! cuts, and whatever the reader is not sure of fails the run.

mod common;

use common::{config, rules, run};
use gcode_sim::Outcome;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "haas", "centroid"];

/// The moves without their line numbers.
fn path(o: &Outcome) -> Vec<String> {
    let moves = o.program.moves.iter();
    moves
        .map(|m| format!("{:?} {:?} {:?} {:?}", m.kind, m.from, m.to, m.tool))
        .collect()
}

fn go(control: &str, body: &str) -> Outcome {
    run(control, &format!("{HEAD}{body}G0 Z5.\nM30\n"), None)
}

/// Both run with no error and give the same moves.
fn same(control: &str, with: &str, written: &str) {
    let (a, b) = (go(control, with), go(control, written));
    for o in [&a, &b] {
        assert_eq!(
            o.report.errors, 0,
            "{control}: {:?}\n{with}",
            o.report.issues
        );
    }
    assert_eq!(path(&a), path(&b), "{control}\n{with}");
}

/// The run fails with a `macro` error on that line of the body, and its text has `why`.
fn refused(control: &str, body: &str, line: usize, why: &str) {
    let o = go(control, body);
    let found = o.report.issues.iter();
    let mut found = found.filter(|i| i.rule == "macro" && i.line == line + 4);
    assert!(
        !o.report.pass && found.any(|i| i.text.contains(why)),
        "{control}: {why}: {:?}\n{body}",
        o.report.issues
    );
}

#[test]
fn a_step_pocket_with_variables_is_the_written_out_one() {
    let with = "#100=12. (length)\n#101 = 8\nN10 #102=-1.5 ; step\n#103=#102\n\
        G1 Z#103 F[50*2]\nG1 X#100\ng1 y[#101/2] (half)\nG1 X[#100-[#101*1.5]]\n\
        #103=[#103+#102]\nG1 Z#103\nG2 X#101 Y4. I[#101/2] J0.\n";
    let written = "G1 Z-1.5 F100\nG1 X12.\nG1 Y4.\nG1 X0.\nG1 Z-3.\nG2 X8. Y4. I4. J0.\n";
    for control in FIVE {
        same(control, with, written);
    }
}

#[test]
fn a_depth_step_in_a_subprogram_counts_on() {
    for (control, call, sub) in [
        ("fanuc", "M98 P100 L3", "O100"),
        ("haas", "M97 P100 L3", "N100"),
        ("linuxcnc", "M98 P100 L3", "O100"),
    ] {
        let text =
            format!("O1\n{HEAD}#1=0.\n{call}\nG0 Z5.\nM30\n{sub}\n#1=[#1-1.]\nG1 Z#1 F100\nM99\n");
        let o = run(control, &text, None);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let z: Vec<f64> = o.program.moves.iter().map(|m| m.to[2]).collect();
        assert!(z.ends_with(&[-1.0, -2.0, -3.0, 5.0]), "{control}: {z:?}");
    }
}

#[test]
fn a_call_has_its_own_local_variables() {
    for control in ["linuxcnc", "tormach"] {
        let sub = "o9 sub\nG1 Z#1 F100\n#1=-9.\n#31=4.\no9 endsub\n";
        let text = format!("{sub}{HEAD}#1=-3.\no9 call [-1.5]\nG1 Z#1\nG1 X#31\nM2\n");
        let o = run(control, &text, None);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let to: Vec<_> = o.program.moves.iter().map(|m| (m.to[0], m.to[2])).collect();
        assert!(
            to.ends_with(&[(0.0, -1.5), (0.0, -3.0), (4.0, -3.0)]),
            "{to:?}"
        );
        // One that the call does not give: the pages do not agree on its value.
        let text = format!("{sub}{HEAD}#1=-3.\no9 call\nM2\n");
        let o = run(control, &text, None);
        assert!(rules(&o).contains(&("macro", 2)), "{control}");
        // A value that is not known is an error where it is used, and at the call.
        let text = format!("{sub}{HEAD}o9 call [#7]\nM2\n");
        assert!(rules(&run(control, &text, None)).contains(&("macro", 2)));
    }
    // No page says what PathPilot does with the local variables at an M98.
    let text = format!("O1\n{HEAD}#1=-1.\nM98 P100\nM30\nO100\nG1 Z#1 F100\nM99\n");
    assert!(rules(&run("tormach", &text, None)).contains(&("macro", 10)));
}

#[test]
fn a_variable_with_no_value_is_an_error() {
    for control in FIVE {
        refused(control, "G1 Z#5 F100\n", 1, "#5 has no value");
        refused(control, "#6=[#5+1]\nG1 Z#6 F100\n", 1, "#5 has no value");
        refused(control, "#6=[#5+1]\nG1 Z#6 F100\n", 2, "#6 has no value");
        // A statement that is not run leaves no old value behind.
        refused(
            control,
            "#1=-1.\n#1=SQRT[#1]\nG1 Z#1 F100\n",
            3,
            "#1 has no value",
        );
        // The switch of the control decides if it is set (#195).
        refused(
            control,
            "#1=-1.\n/#1=-2.\nG1 Z#1 F100\n",
            3,
            "starts with /",
        );
        refused(control, "#1=-1. #2=3.\nG1 Z#1 F100\n", 2, "#1 has no value");
    }
}

#[test]
fn system_variables_are_errors() {
    for control in FIVE {
        for n in ["#5221", "#0", "#5041"] {
            refused(control, &format!("G1 Z{n} F100\n"), 1, "for free use");
            refused(control, &format!("{n}=5.\n"), 1, "for free use");
        }
    }
    refused("haas", "#709=1.\n", 1, "for free use");
    refused("centroid", "#300=1.\n", 1, "for free use");
}

#[test]
fn conditions_stay_errors_where_no_rules_are_read() {
    for control in ["linuxcnc", "tormach", "centroid"] {
        for line in ["IF [#1 GT 0] THEN #1=2.", "N10 IF [#1 GT 5] GOTO 10"] {
            refused(control, &format!("#1=1.\n{line}\n"), 2, "not simulated");
        }
    }
}

#[test]
fn unpaired_loops_and_functions_and_calls_are_errors() {
    for control in FIVE {
        for line in [
            "IF [#1 GT 0] GOTO 10",
            "WHILE [#1 LT 5] DO1",
            "END1",
            "GOTO 10",
            "#1=POW[#1,2]",
            "#1=#<depth>",
            "#1=[#1**2]",
            "G#1 X5.",
            "G1 X#1 M#1",
            "N#1 G1 X5.",
            "M98 P#1",
            "G1 X#1 Y",
            "G1 X#1 (a) =5",
            "G1 X#1+2",
            "G1 X5#1",
            "G1 X#1 ,R2.",
            "G1 X#1 / Y5.",
            "T[#1/2.5]",
        ] {
            refused(
                control,
                &format!("#1=1.\n{line}\n"),
                2,
                line.split(' ').next().unwrap(),
            );
        }
        let o = go(control, "#1=1.\nG65 P9000 X#1\n");
        assert!(
            !o.report.pass && rules(&o).iter().any(|r| r.1 == 6),
            "{control}"
        );
        // An O number starts a subprogram, with a variable on its line too (#160).
        let o = go(control, "#1=1.\nO200 G0 X#1\n");
        assert!(rules(&o).contains(&("subprogram", 6)), "{control}");
        assert!(!o.report.pass, "{control}");
    }
}

#[test]
fn a_formula_outside_brackets() {
    same(
        "fanuc",
        "#1=2.\n#2=#1*3.-1.\nG1 X#2 F100\n",
        "G1 X5. F100\n",
    );
    // A / there may skip the rest of the block (B-63944EN/02 p.509).
    refused("fanuc", "#1=2.\n#1=#1/2.\n", 2, "write brackets");
    for control in ["linuxcnc", "tormach", "haas", "centroid"] {
        refused(control, "#1=2.\n#1=#1+2.\n", 2, "write brackets");
    }
}

#[test]
fn a_value_is_rounded_as_the_control_does() {
    let thirds = "#1=[10./3.]\nG1 G91 X#1 F100\nX#1\nX#1\nG90\n";
    let x = |control: &str| {
        let o = go(control, thirds);
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        let warned = rules(&o).iter().filter(|r| r.0 == "macro-rounding").count();
        (o.program.moves.last().unwrap().to[0], warned)
    };
    assert!((x("fanuc").0 - 9.999).abs() < 1e-9 && x("fanuc").1 == 1);
    assert!((x("haas").0 - 9.999).abs() < 1e-9 && x("haas").1 == 0);
    assert!((x("linuxcnc").0 - 10.0).abs() < 1e-9);
    // Four decimals in inch, also when the G20 is in the same block.
    let text = "G90 G17\nT1 M6\nM3\n#1=[1./30.]\nG20 G0 X#1 Y0. Z1.\nM30\n";
    let o = run("haas", text, None);
    let x = o.program.moves.last().unwrap().to[0];
    assert!((x - 0.0333 * 25.4).abs() < 1e-9, "{x}");
}

/// Haas 96-8210 p.332 and p.397, FANUC B-64694EN-2/01 p.199: an angle has 3 decimals, also in inch.
#[test]
fn an_angle_in_inch_is_rounded_as_an_angle() {
    let text = |g68: &str| {
        format!(
            "G20 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z1.\n{g68}\nG1 X20. Y0. F100\nG69\nG0 Z2.\nM30\n"
        )
    };
    for control in ["haas", "fanuc"] {
        for (with, written) in [
            ("G68 X0. Y0. R[0.0006]", "G68 X0. Y0. R0.001"),
            ("G68 X0. Y0. R[22.12345]", "G68 X0. Y0. R22.123"),
            // The centre in the same block is still a length.
            ("G68 X[0.12344] Y0. R[0.0004]", "G68 X0.1234 Y0. R0."),
        ] {
            let run = |g68: &str| run(control, &text(g68), None);
            let (a, b) = (run(with), run(written));
            assert_eq!(a.report.errors, 0, "{control}: {:?}", a.report.issues);
            assert_eq!(b.report.errors, 0, "{control}: {:?}", b.report.issues);
            assert_eq!(path(&a), path(&b), "{control}: {with}");
        }
    }
}

#[test]
fn a_whole_value_is_in_whole_units() {
    for control in ["fanuc", "haas"] {
        same(control, "#1=10\nG1 X#1 F100\nY[4]\n", "G1 X10. F100\nY4.\n");
        // A number that is written in the block still needs its point.
        let o = go(control, "#1=10\nG1 X#1 Y5 F100\n");
        assert!(rules(&o).contains(&("no-decimal-point", 6)), "{control}");
    }
}

#[test]
fn a_fanuc_repeat_count_from_a_variable_is_not_guessed() {
    refused(
        "fanuc",
        "#1=2.4\nG91 G81 X5. Z-1. R-1. K#1 F100\n",
        2,
        "K from a variable",
    );
    refused(
        "fanuc",
        "#1=2.4\nG91 G81 X5. Z-1. R-1. L#1 F100\n",
        2,
        "L from a variable",
    );
}

#[test]
fn a_tool_and_an_end_from_a_block_with_variables() {
    let text = "G21 G90 G17\n#1=5\nT#1 M6\nM3\nG0 X0. Y0. Z5.\n#2=5.\nG0 Z#2 M30\nG1 Z-5. F100\n";
    for control in FIVE {
        let o = run(control, text, None);
        // The M30 is read: the text below it is not run, and that is an error (#111).
        let errors = o.report.issues.iter();
        let errors = errors.filter(|i| i.severity == gcode_sim::issue::Severity::Error);
        let errors: Vec<_> = errors.map(|i| (i.rule, i.line)).collect();
        assert_eq!(errors, [("after-end", 8)], "{control}");
        assert!(
            o.program
                .moves
                .iter()
                .all(|m| m.tool == Some(5) && m.to[2] == 5.0)
        );
    }
}

#[test]
fn other_controls_keep_the_error() {
    for control in ["grbl", "grblhal", "mach3", "mach4", "mazak"] {
        let o = run(control, &format!("{HEAD}#1=5.\nG1 X#1 F100\nM30\n"), None);
        assert!(rules(&o).contains(&("macro", 5)), "{control}");
        assert!(rules(&o).contains(&("macro", 6)), "{control}");
    }
}

#[test]
fn the_move_limit_holds_and_the_pages_are_in_the_report() {
    use gcode_sim::dialect::Dialect;
    let text = "G21 G90\nT1 M6\nM3\n#1=0.\nM98 P100 L9999\nM30\nO100\n#1=[#1+0.001]\nG1 X#1 Y0. Z5. F9\nM99\n";
    let d = Dialect::by_name("fanuc").unwrap();
    let o = gcode_sim::interp::Options::default();
    let p = gcode_sim::interp::interpret_up_to(text, &d, &o, 500);
    assert_eq!(p.moves.len(), 500);
    let capped = p.issues.iter().any(|i| i.rule == "too-many-moves");
    assert!(capped, "{:?}", p.issues);
    for control in FIVE {
        let o = gcode_sim::run("M30\n", "t.nc", None, &config(control)).unwrap();
        let mut sources = o.report.control_sources.iter();
        assert!(sources.any(|s| s.contains("#1-#3")), "{control}");
    }
}
