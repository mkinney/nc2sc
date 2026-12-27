//! Macro statements that are not run (#10): each is an error, and no variable keeps an old value
//! that the control would have changed. Our own short programs.

mod common;

use common::{rules, run};
use gcode_sim::Outcome;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "haas", "centroid"];

fn go(control: &str, body: &str) -> Outcome {
    run(control, &format!("{HEAD}{body}G0 Z5.\nM30\n"), None)
}

fn lowest(o: &Outcome) -> f64 {
    let z = o.program.moves.iter().map(|m| m.to[2]);
    z.fold(f64::INFINITY, f64::min)
}

#[test]
fn an_assignment_that_the_lexer_drops_is_an_error() {
    for control in FIVE {
        for line in [
            "/2 #1=-5.",
            "/9#1=-5.",
            "2 #1=-5.",
            "-#1=-5.",
            "*#1=-5.",
            "$#1=-5.",
            "%#1=-5.",
            "\u{feff}#1=-5.",
            "\u{a0}2 #1=-5. (depth)",
            "2 #[1]=-5.",
        ] {
            let o = go(control, &format!("#1=-1.\n{line}\nG1 Z#1 F100\n"));
            let found = rules(&o);
            assert!(!o.report.pass, "{control}: {line}");
            assert!(found.contains(&("macro", 6)), "{control} {line}: {found:?}");
            // The old value is not cut.
            assert!(found.contains(&("macro", 7)), "{control} {line}: {found:?}");
            assert_eq!(lowest(&o), 5.0, "{control}: {line}");
        }
    }
}

#[test]
fn dropped_text_beside_words_leaves_no_old_value() {
    for control in FIVE {
        for line in ["N10 /2 #1=-5.", "G1 X5. F100 / #1=-5.", "G0 X5. 2 #1=-5."] {
            let o = go(control, &format!("#1=-1.\n{line}\nG1 Z#1 F100\n"));
            let found = rules(&o);
            assert!(found.iter().any(|r| r.1 == 6), "{control} {line}");
            assert!(found.contains(&("macro", 7)), "{control} {line}: {found:?}");
        }
    }
}

#[test]
fn a_comment_with_macro_signs_is_no_statement() {
    for control in FIVE {
        let body = "#1=-1.\n(#1=-5. [old])\n; #1=-5.\n/ (#1=-5.)\nG1 Z#1 F100 (#1=-5.)\n";
        let o = go(control, body);
        // A `;` starts no comment on FANUC and Haas (#204).
        let errors = usize::from(["fanuc", "haas"].contains(&control));
        assert_eq!(o.report.errors, errors, "{control}: {:?}", o.report.issues);
        assert_eq!(rules(&o).contains(&("second-block", 7)), errors == 1);
        assert_eq!(lowest(&o), -1.0, "{control}");
    }
}

#[test]
fn a_statement_that_is_not_run_leaves_no_old_value() {
    for control in FIVE {
        for line in ["IF [1 EQ 1] THEN #1=2.", "G1 X5. F100 #1=2.", "(c) / #1=2."] {
            // Those two run it (#202, tests/macro_flow.rs).
            if line.starts_with("IF") && ["fanuc", "haas"].contains(&control) {
                continue;
            }
            let o = go(control, &format!("#1=1.\n{line}\nG1 X#1 F100\n"));
            let found = rules(&o);
            for at in [6, 7] {
                let there = found.contains(&("macro", at));
                assert!(there, "{control} {line}: {found:?}");
            }
        }
        // A block that sets nothing takes no value away, also with a = in its comment.
        let o = go(control, "#1=1.\nG1 X#9 F100 (a=b)\nG1 X#1 F100\n");
        let found = rules(&o);
        assert!(found.contains(&("macro", 6)), "{control}");
        assert!(!found.contains(&("macro", 7)), "{control}: {found:?}");
    }
}

#[test]
fn pathpilot_has_the_order_of_the_operators_and_computed_numbers() {
    let body = "#1=10.\n#2=1.\n#31=2\nG1 X[#1+#2*3] F100\nX[#1-3-2]\nX##31\nX#[#31-1]\n";
    for control in ["tormach", "linuxcnc"] {
        let o = go(control, body);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let x: Vec<f64> = o.program.moves.iter().map(|m| m.to[0]).collect();
        assert!(
            x.ends_with(&[13.0, 5.0, 1.0, 10.0, 10.0]),
            "{control} {x:?}"
        );
    }
}

#[test]
fn fanuc_variables_of_an_option_get_one_warning() {
    let warned = |control: &str, body: &str| {
        let o = go(control, body);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let found = rules(&o);
        let found = found.iter().filter(|r| r.0 == "macro-option");
        found.map(|r| r.1).collect::<Vec<_>>()
    };
    let body = "#149=1.\n#549=1.\n#150=2.\n#999=3.\nG1 X#150 Y#999 F100\n";
    assert_eq!(warned("fanuc", body), [7]);
    assert_eq!(warned("fanuc", "#550=2.\nG1 X#550 F100\n"), [5]);
    let standard = "#33=1.\n#100=1.\n#149=1.\n#500=1.\n#549=1.\nG1 X#549 F100\n";
    assert!(warned("fanuc", standard).is_empty());
}

/// Haas 96-8210 p.309: #147 to #199 are for probe values when that option is installed.
#[test]
fn haas_variables_for_probe_values_get_one_warning() {
    let warned = |body: &str| {
        let o = go("haas", body);
        assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
        let found = o.report.issues.iter().filter(|i| i.rule == "macro-option");
        found
            .map(|i| (i.line, i.text.contains("probe")))
            .collect::<Vec<_>>()
    };
    assert_eq!(warned("#150=5.\nG1 X#150 F100\n"), [(5, true)]);
    let body = "#146=1.\n#147=2.\n#199=3.\nG1 X#147 Y#199 F100\n";
    assert_eq!(warned(body), [(6, true)]);
    assert_eq!(warned("#1=199.\n#[#1]=2.\nG1 X#199 F100\n"), [(6, true)]);
    let free = "#33=1.\n#100=1.\n#146=1.\n#500=1.\n#600=3.\nG1 X#146 Y#600 F100\n";
    assert!(warned(free).is_empty());
}

#[test]
fn a_call_value_that_is_not_known_is_an_error_at_the_call() {
    for control in ["linuxcnc", "tormach"] {
        let go = |call: &str| {
            let text = format!("o9 sub\nG1 X#1 F100\no9 endsub\n{HEAD}#2=5.\n{call}\nM2\n");
            run(control, &text, None)
        };
        // The subroutine does not use the second value.
        for (value, why) in [
            ("#5221", "system variable"),
            ("#7", "no value"),
            ("#<depth>", "a parameter with a name"),
        ] {
            let o = go(&format!("o9 call [5.] [{value}]"));
            let mut found = o.report.issues.iter();
            let there = found.any(|i| i.rule == "macro" && i.line == 9 && i.text.contains(why));
            assert!(
                there && !o.report.pass,
                "{control} {value}: {:?}",
                o.report.issues
            );
        }
        let o = go("o9 call [5.] [#2]");
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
    }
}

#[test]
fn a_comment_before_a_linuxcnc_assignment_is_read() {
    let o = go(
        "linuxcnc",
        "(depth) #1=-2.\nN5 (a) (b) #2=1.\nG1 Z#1 X#2 F100\n",
    );
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    assert_eq!(lowest(&o), -2.0);
    // The / still counts behind the N number.
    let o = go("linuxcnc", "#1=-1.\n(a) /#1=-2.\nG1 Z#1 F100\n");
    assert!(rules(&o).contains(&("macro", 6)) && rules(&o).contains(&("macro", 7)));
}
