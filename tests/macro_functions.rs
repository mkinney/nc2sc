//! Functions in macro formulas (#205): a program with SIN, SQRT, FIX and the others cuts what the
//! written-out one cuts, and a function whose result no page settles fails the run.
//! Provenance: our own hand-written programs; the control facts are named in `src/functions.rs`.

mod common;

use common::{rules, run};
use gcode_sim::Outcome;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const TWO: [&str; 2] = ["fanuc", "haas"];

fn go(control: &str, body: &str) -> Outcome {
    run(control, &format!("O1\n{HEAD}{body}G0 Z5.\nM30\n"), None)
}

/// The moves without their line numbers.
fn path(o: &Outcome) -> Vec<String> {
    let moves = o.program.moves.iter();
    moves
        .map(|m| format!("{:?} {:?} {:?} {:?}", m.kind, m.from, m.to, m.tool))
        .collect()
}

/// Both run with no error and give the same moves. The result is how often `macro-rounding` warns
/// about FIX or FUP in the first.
fn same(control: &str, with: &str, written: &str) -> usize {
    let (a, b) = (go(control, with), go(control, written));
    for o in [&a, &b] {
        assert_eq!(
            o.report.errors, 0,
            "{control}: {:?}\n{with}",
            o.report.issues
        );
    }
    assert_eq!(path(&a), path(&b), "{control}\n{with}");
    let all = a.report.issues.iter();
    all.filter(|i| i.rule == "macro-rounding" && i.text.contains("FIX"))
        .count()
}

/// The run fails with a `macro` error on that line of the body, and its text has `why`.
fn refused(control: &str, body: &str, line: usize, why: &str) {
    let o = go(control, body);
    let mut found = o.report.issues.iter();
    assert!(
        !o.report.pass
            && found.any(|i| i.rule == "macro" && i.line == line + 5 && i.text.contains(why)),
        "{control}: {why}: {:?}\n{body}",
        o.report.issues
    );
}

#[test]
fn a_bolt_circle_is_the_written_out_one() {
    // Six holes on a radius of 10, by hand: 10 cos 60 = 5, 10 sin 60 = 8.660.
    let with = "#1=0\nWHILE [#1 LT 6] DO1\n\
                G0 X[10.*COS[#1*60.]] Y[10.*SIN[#1*60.]]\nG1 Z-1. F100.\nG0 Z5.\n\
                #1=[#1+1]\nEND1\n";
    let holes = [
        "X10. Y0.",
        "X5. Y8.66",
        "X-5. Y8.66",
        "X-10. Y0.",
        "X-5. Y-8.66",
        "X5. Y-8.66",
    ];
    let written: String = holes
        .iter()
        .map(|h| format!("G0 {h}\nG1 Z-1. F100.\nG0 Z5.\n"))
        .collect();
    for control in TWO {
        same(control, with, &written);
    }
}

#[test]
fn equal_steps_down_from_fix() {
    // 7 mm in steps of at most 2 mm: 4 steps of 1.75 mm.
    let with = "#1=7.\n#2=[FIX[#1/2.]+1]\n#3=[#1/#2]\n#4=0\nWHILE [#4 LT #2] DO1\n\
                #4=[#4+1]\nG1 Z[0-[#4*#3]] F100.\nEND1\n";
    let written = "G1 Z-1.75 F100.\nZ-3.5\nZ-5.25\nZ-7.\n";
    for control in TWO {
        assert_eq!(same(control, with, written), 0, "{control}");
    }
}

#[test]
fn a_side_from_two_others_and_its_angle() {
    let with = "#1=3.\n#2=4.\n#3=SQRT[[#1*#1]+[#2*#2]]\nG1 X#3 F100.\n\
                #4=ATAN[1.]\nG1 X[#4/9.]\nIF [ABS[0-#1] GT 2.] THEN #5=ROUND[#3/2.1]\nG1 X#5\n";
    for control in TWO {
        same(control, with, "G1 X5. F100.\nG1 X5.\nG1 X2.\n");
    }
    // Up 1 and back 1 is 135 degrees.
    let with = "#1=1.\n#2=ATAN[#1]/[0-#1]\nG1 X[#2/27.] F100.\n";
    same("fanuc", with, "G1 X5. F100.\n");
}

#[test]
fn a_whole_number_in_fix_is_a_warning_and_nearly_one_an_error() {
    for control in TWO {
        let written = "G1 X2. F100.\n";
        // FANUC names this doubt: 0.002 times 1000 can be a little less than 2 in a control.
        let with = "#1=[0.002*1000.]\n#2=FIX[#1]\nG1 X#2 F100.\n";
        assert_eq!(same(control, with, written), 1, "{control}");
        assert_eq!(same(control, "G1 X[FIX[2.]] F100.\n", written), 1);
        assert_eq!(same(control, "G1 X[FIX[2.001]] F100.\n", written), 0);
        // In a condition too.
        let with = "IF [FIX[2.] EQ 2] THEN #2=2.\nG1 X#2 F100.\n";
        assert_eq!(same(control, with, written), 1, "{control}");
        refused(control, "#1=FIX[[0.1+0.2]*10.]\n", 1, "so near to the step");
    }
}

/// The lines of the body with the warning on FIX and FUP, in the order of the report.
fn warned(control: &str, body: &str) -> Vec<usize> {
    let o = go(control, body);
    assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
    let all = o.report.issues.iter();
    all.filter(|i| i.rule == "macro-rounding" && i.text.contains("FIX"))
        .map(|i| i.line - 5)
        .collect()
}

#[test]
fn each_line_with_fix_of_a_whole_number_is_named_once() {
    for control in TWO {
        let two = "#1=FIX[6./2.]\nG1 X#1 F100.\n#20=8.\n#21=4.\n#2=FIX[#20/#21]\nG1 X#2\n";
        assert_eq!(warned(control, two), [1, 5], "{control}");
        // Line 3 runs three times, always with a whole number. Line 4 has two of them.
        let in_loop = "#1=0\nWHILE [#1 LT 3] DO1\n#1=[FIX[#1]+1]\n#2=[FIX[2.]+FIX[3.]]\n\
                       G1 X#1 F100.\nEND1\n";
        assert_eq!(warned(control, in_loop), [3, 4], "{control}");
        // The condition and the setting are one line.
        let both = "IF [FIX[2.] EQ 2] THEN #2=FIX[3.]\nG1 X#2 F100.\n";
        assert_eq!(warned(control, both), [1], "{control}");
    }
}

/// The lines of the body with the warning on a comparison at its limit.
fn at_limit(control: &str, body: &str) -> Vec<usize> {
    let o = go(control, body);
    assert_eq!(
        o.report.errors, 0,
        "{control}: {:?}\n{body}",
        o.report.issues
    );
    let all = o.report.issues.iter();
    all.filter(|i| i.rule == "macro-rounding" && i.text.contains("values of the condition"))
        .map(|i| i.line - 5)
        .collect()
}

#[test]
fn a_comparison_at_the_limit_of_a_function_is_a_warning() {
    for control in TWO {
        for word in ["EQ", "NE", "GT", "GE", "LT", "LE"] {
            let body = format!("#1=4.\nIF [SQRT[#1] {word} 2.] THEN #2=1.\n");
            assert_eq!(at_limit(control, &body), [2], "{control} {word}");
            let body = format!("IF [2. {word} SQRT[4.1]] THEN #2=1.\n");
            assert!(at_limit(control, &body).is_empty(), "{control} {word}");
        }
        // With the switch on, #1 keeps the value of the function.
        let body = "#1=SQRT[4.]\n/#1=2.\nIF [#1 EQ 2.] THEN #2=1.\n";
        assert_eq!(at_limit(control, body), [3], "{control}");
        // Through variables, a formula, a jump and a loop, which names its line once.
        let body = "#1=SQRT[4.]\n#2=[ABS[#1]+1.]\nIF [#2 GT 3.] GOTO 10\nN10 #3=#2\n";
        assert_eq!(at_limit(control, body), [3], "{control}");
        let body = "#5=0\nWHILE [#5 LT 3] DO1\n#5=[#5+1]\nIF [SQRT[4.] GE 2.] THEN #6=1.\nEND1\n";
        assert_eq!(at_limit(control, body), [4], "{control}");
    }
}

#[test]
fn a_comparison_of_whole_numbers_and_written_values_is_no_warning() {
    for control in TWO {
        for body in [
            "#1=0\nWHILE [#1 LT 3] DO1\n#1=[#1+1]\nEND1\n",
            "#1=0.5\nIF [#1 EQ 0.5] THEN #2=1.\n",
            // ROUND gives a whole number, whatever the control has before it.
            "#1=ROUND[SQRT[4.]]\nIF [#1 EQ 2.] THEN #2=1.\n",
            // The variable has a new value, and the function before it is of another line.
            "#1=SQRT[4.]\n#1=2.\nIF [#1 EQ 2.] THEN #2=1.\n",
            "G1 X[SQRT[4.]] F100.\nIF [2. EQ 2.] THEN #2=1.\n",
            "#[SQRT[4.]]=2.\nIF [#2 EQ 2.] THEN #3=1.\n",
        ] {
            assert!(at_limit(control, body).is_empty(), "{control}\n{body}");
        }
    }
}

#[test]
fn the_value_of_a_macro_call_keeps_its_doubt() {
    for control in TWO {
        for (value, wanted) in [("[SQRT[4.]]", 1), ("2.", 0), ("[1.+1.]", 0)] {
            let text = format!(
                "O1\n{HEAD}G65 P9100 X{value}\nG0 Z5.\nM30\n\
                 O9100\nIF [#24 EQ 2.] THEN #1=1.\nG1 X#1 F100.\nM99\n"
            );
            let o = run(control, &text, None);
            assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
            let all = o.report.issues.iter();
            let found = all.filter(|i| i.text.contains("values of the condition"));
            assert_eq!(found.count(), wanted, "{control} {value}");
        }
    }
}

#[test]
fn an_angle_of_two_sides_after_then() {
    let with = "IF [1 EQ 1] THEN #1=ATAN[1.]/[1.]\nG1 X[#1/9.] F100.\n";
    same("fanuc", with, "G1 X5. F100.\n");
    // The condition is false: the setting is passed over, and no old value goes.
    let with = "#1=5.\nIF [1 EQ 2] THEN #1=ATAN[1.]/[1.]\nG1 X#1 F100.\n";
    same("fanuc", with, "G1 X5. F100.\n");
    for control in TWO {
        let body = "IF [1 EQ 1] THEN #1=ATAN[1.]/2.\n";
        assert!(!go(control, body).report.pass, "{control}");
    }
    let body = "IF [1 EQ 1] THEN #1=ATAN[1.]/[1.]\n";
    refused("haas", body, 1, "after ATAN[..]");
}

#[test]
fn a_minus_sign_before_a_function_gets_the_reason_of_its_control() {
    refused("haas", "#1=-SIN[30.]\n", 1, "write [0-SIN[#1]]");
    refused("fanuc", "#1=-SIN[30.]\n", 1, "no page of this control");
    for control in TWO {
        same(
            control,
            "#1=[0-SIN[30.]]\nG1 X[#1*2.] F100.\n",
            "G1 X-1. F100.\n",
        );
    }
    // The second form of the page of ATAN is not read.
    refused("fanuc", "#1=ATAN[1.,1.]\n", 1, "not expected");
}

#[test]
fn what_no_page_settles_is_an_error() {
    for control in TWO {
        for (value, why) in [
            ("ASIN[0-0.5]", "another range"),
            ("SQRT[0-4.]", "no value for -4"),
            ("TAN[90.]", "no value for 90"),
            ("ATAN[1.]/2.", "after ATAN[..]"),
            ("ROUND[2.5]", "so near to the step"),
            ("SIN 30.", "is not read here"),
            ("[7. MOD 2.]", "no MOD"),
        ] {
            refused(control, &format!("#1={value}\n"), 1, why);
            // The variable has no old value then.
            let body = format!("#1=3.\n#1={value}\nG1 X#1 F100.\n");
            refused(control, &body, 3, "#1 has no value");
        }
        refused(
            control,
            "G1 X[ROUND[2.2]] F100.\n",
            1,
            "step of the address",
        );
        refused(control, "G1 XSIN[30.] F100.\n", 1, "in the brackets");
    }
    for value in [
        "FUP[1.2]",
        "LN[2.]",
        "EXP[1.]",
        "ATAN[1.]/[2.]",
        "ATAN[0-1.]",
    ] {
        refused("haas", &format!("#1={value}\n"), 1, "ATAN");
        let o = go("fanuc", &format!("#1={value}\n"));
        assert_eq!(o.report.errors, 0, "{value}: {:?}", o.report.issues);
    }
}

#[test]
fn a_function_in_the_value_of_a_macro_call() {
    let text =
        format!("O1\n{HEAD}G65 P9100 X[10.*SIN[30.]]\nG0 Z5.\nM30\nO9100\nG1 X#24 F100.\nM99\n");
    for control in TWO {
        let o = run(control, &text, None);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        assert!(o.program.moves.iter().any(|m| (m.to[0] - 5.0).abs() < 1e-9));
    }
}

#[test]
fn the_other_controls_keep_the_error() {
    for control in ["linuxcnc", "tormach", "centroid"] {
        let o = run(control, &format!("{HEAD}#1=SIN[30.]\nM30\n"), None);
        assert!(rules(&o).contains(&("macro", 5)), "{control}");
    }
}
