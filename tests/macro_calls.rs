//! G65 with letter values to a macro in the same file (#10): it cuts what the written-out program
//! cuts, each macro has its own local variables, and what no manual page settles fails the run.
//! Provenance: our own hand-written programs; the control facts are named in `src/macro_call.rs`.

mod common;

use common::{config, rules, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const THREE: [&str; 3] = ["fanuc", "haas", "centroid"];

/// The macros stand above the main program on Centroid and below it on the others.
fn program(control: &str, main: &str, macros: &str) -> String {
    if control == "centroid" {
        return format!("{macros}{HEAD}{main}G0 Z5.\nM30\n");
    }
    format!("O1\n{HEAD}{main}G0 Z5.\nM30\n{macros}")
}

fn go(control: &str, main: &str, macros: &str) -> Outcome {
    run(control, &program(control, main, macros), None)
}

/// The moves without their line numbers.
fn path(o: &Outcome) -> Vec<String> {
    let moves = o.program.moves.iter();
    moves
        .map(|m| format!("{:?} {:?} {:?} {:?}", m.kind, m.from, m.to, m.tool))
        .collect()
}

fn errors(o: &Outcome) -> Vec<(&'static str, &str)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.text.as_str()))
        .collect()
}

/// The run has no error, and cuts what `written` cuts.
fn same(control: &str, main: &str, macros: &str, written: &str) {
    let (a, b) = (go(control, main, macros), go(control, written, ""));
    assert_eq!(errors(&a), [], "{control}\n{main}");
    assert_eq!(errors(&b), [], "{control}\n{written}");
    assert_eq!(path(&a), path(&b), "{control}\n{main}");
}

fn refused(control: &str, main: &str, macros: &str, rule: &str, why: &str) {
    let o = go(control, main, macros);
    let named = errors(&o)
        .iter()
        .any(|(r, text)| *r == rule && text.contains(why));
    assert!(
        named && !o.report.pass,
        "{control}: {why}: {:?}\n{main}",
        o.report.issues
    );
}

#[test]
fn a_step_pocket_macro_is_the_written_out_program() {
    // X, Y: the corner; I, J: the size; Z: the depth; F: the feed.
    let pocket =
        "O9100\nG0 X#24 Y#25\nG1 Z#26 F#9\nG1 X[#24+#4]\nY[#25+#5]\nX#24\nY#25\nG0 Z5.\nM99\n";
    let main = "#100=-1.5\nG65 P9100 X1. Y2. I8. J6. Z#100 F200.\n\
                G65 P9100 X-12. Y[1.+1.] I8. J6. Z[#100*2.] F200. (deeper)\n";
    let one = |x: f64, z: f64| {
        let to = x + 8.0;
        format!("G0 X{x:.1} Y2.\nG1 Z{z:.1} F200.\nG1 X{to:.1}\nY8.\nX{x:.1}\nY2.\nG0 Z5.\n")
    };
    let written = one(1.0, -1.5) + &one(-12.0, -3.0);
    for control in THREE {
        same(control, main, pocket, &written);
    }
}

#[test]
fn the_words_of_the_call_move_nothing() {
    let nothing = "O9100\n#1=#24\nM99\n";
    for control in THREE {
        let main = "G1 Z-1. F100.\nG65 P9100 X15. Y15. Z-9. F1.\nG1 X5.\n";
        same(control, main, nothing, "G1 Z-1. F100.\nG1 X5.\n");
    }
}

#[test]
fn each_macro_has_its_own_local_variables() {
    // The inner macro sets #24 and #33; the outer one and the main program keep theirs.
    let macros = "O9200\n#24=9.\n#33=9.\n#101=#26\nM99\n\
                  O9100\nG65 P9200 Z[#26-1.]\nG1 Z#26 F100.\nG1 X#24\nG1 Z#101\nM99\n";
    let main = "#24=3.\n#33=4.\nG65 P9100 X7. Z-1.\nG1 X#24\nG1 X#33\n";
    let written = "G1 Z-1. F100.\nG1 X7.\nG1 Z-2.\nG1 X3.\nG1 X4.\n";
    for control in THREE {
        same(control, main, macros, written);
    }
    // An M98 shares them.
    let macros = "O9200\nG1 Z#26 F100.\n#24=6.\nM99\nO9100\nM98 P9200\nG1 X#24\nM99\n";
    for control in THREE {
        let written = "G1 Z-1. F100.\nG1 X6.\n";
        same(control, "G65 P9100 X7. Z-1.\n", macros, written);
    }
}

#[test]
fn a_letter_that_the_call_does_not_give_has_no_value() {
    let macros = "O9100\nG1 Z#26 F100.\nG1 X#24\nM99\n";
    for control in THREE {
        // The caller's own #24 is not seen in the macro.
        let main = "#24=5.\nG65 P9100 Z-1.\n";
        refused(control, main, macros, "macro", "#24 has no value");
    }
}

#[test]
fn a_value_that_is_not_known_is_an_error_at_the_call() {
    let unused = "O9100\nM99\n";
    for control in THREE {
        for (value, why) in [
            ("#7", "#7 has no value"),
            ("#5221", "for free use"),
            ("ABS[#1]", "cannot be read"),
            ("SQRT[4.]", "cannot be read"),
            ("1.5+2", "+"),
        ] {
            let main = format!("G65 P9100 X{value}\n");
            let o = go(control, &main, unused);
            let line = if control == "centroid" { 7 } else { 6 };
            let at = o.report.issues.iter();
            let mut at = at.filter(|i| i.line == line && i.severity == Severity::Error);
            assert!(
                at.any(|i| i.text.contains(why)) && !o.report.pass,
                "{control}: {value}: {:?}",
                o.report.issues
            );
        }
    }
}

/// FANUC B-63944EN/02 p.467 and Haas 96-8210 p.306: the step of a number with no point depends on
/// its letter and on settings. Haas: D, E, F, H, S and T stay whole.
#[test]
fn a_value_with_no_decimal_point() {
    let macros = "O9100\nG1 Z-1. F#9\nG1 X#24\nM99\n";
    for control in ["fanuc", "haas"] {
        let main = "G65 P9100 X7 F100.\n";
        refused(control, main, macros, "macro", "X has no decimal point");
    }
    refused(
        "fanuc",
        "G65 P9100 X7. F100\n",
        macros,
        "macro",
        "F has no decimal point",
    );
    let written = "G1 Z-1. F100.\nG1 X7.\n";
    same("haas", "G65 P9100 X7. F100\n", macros, written);
    same("centroid", "G65 P9100 X7 F100\n", macros, written);
}

#[test]
fn a_repeat_keeps_the_variables_on_haas_only() {
    let macros = "O9100\n#26=[#26-1.]\nG1 Z#26 F100.\nM99\n";
    // 96-8210 p.307: the letters set the variables the first time only.
    let written = "G1 Z-1. F100.\nG1 Z-2.\nG1 Z-3.\n";
    same("haas", "G65 P9100 L3 Z0.\n", macros, written);
    for control in ["fanuc", "centroid"] {
        let main = "G65 P9100 L3 Z0.\n";
        refused(control, main, macros, "macro", "#26 has no value");
        // One that the macro leaves as it was is known in both readings.
        let bore = "O9100\nG1 Z#26 F100.\nG1 Z#18\nM99\n";
        let written = "G1 Z-1. F100.\nG1 Z1.\nG1 Z-1.\nG1 Z1.\n";
        same(control, "G65 P9100 L2 Z-1. R1.\n", bore, written);
    }
}

#[test]
fn a_count_of_zero_skips_the_call_on_centroid() {
    let macros = "O9100\nG1 Z-1. F100.\nM99\n";
    same("centroid", "G65 P9100 L0\n", macros, "");
    for control in ["fanuc", "haas"] {
        let main = "G65 P9100 L0\n";
        refused(control, main, macros, "subprogram", "repeat count of 0");
    }
}

#[test]
fn a_call_that_cannot_be_followed_is_an_error() {
    for control in THREE {
        let macros = "O9100\nG1 Z-1. F100.\nM99\n";
        for (main, why) in [
            ("G65 P9300 X1.\n", "O9300 is not in this program"),
            ("G65 X1.\n", "no P"),
            ("G90 G65 P9100\n", "not the first word"),
            ("G65 P9100 X1. X2.\n", "X is twice"),
            ("#1=9100.\nG65 P#1\n", "digits only"),
        ] {
            refused(control, main, macros, "subprogram", why);
        }
        let itself = "O9100\nG65 P9100\nM99\n";
        refused(control, "G65 P9100\n", itself, "subprogram", "calls itself");
        // A macro that is called with a variable is found too.
        let main = "#100=-2.\nG65 P9100 Z#100\n";
        same(control, main, macros, "G1 Z-1. F100.\n");
    }
    // B-63944EN/02 p.464: five levels.
    let deep: String = (1..=6)
        .map(|n| format!("O{}\nG65 P{}\nM99\n", 100 + n, 101 + n))
        .collect();
    let main = "G65 P101\n";
    refused("fanuc", main, &deep, "subprogram", "more than 5");
}

/// Text that stands around the G65 and that the call does not run must not go away in silence: the
/// macro would cut at the old Z.
#[test]
fn an_assignment_in_the_line_of_a_call_is_refused() {
    let macros = "O9100\nG1 Z#100 F100.\nM99\n";
    for control in THREE {
        for line in [
            "N10 #100=-9. G65 P9100",
            "N#5221 G65 P9100",
            "N1.2.3 G65 P9100",
            "N10 G65 P9100 #100=-9.",
        ] {
            let main = format!("#100=-1.\n{line}\n");
            refused(control, &main, macros, "subprogram", "G65");
        }
        // No G65 word is read here: the line is refused as macro text.
        for line in ["#100=-9. G65 P9100", "N10 G65 #100=-9. P9100"] {
            let o = go(control, &format!("#100=-1.\n{line}\n"), macros);
            assert!(
                !o.report.pass && !errors(&o).is_empty(),
                "{control}: {line}"
            );
        }
        let main = "#100=-1.\nN0010 G65 P9100\n";
        same(control, main, macros, "G1 Z-1. F100.\n");
    }
}

#[test]
fn a_call_with_a_slash_leaves_a_common_variable_unsure() {
    let macros = "O9100\n#100=#26\nG1 Z#100 F100.\nM99\n";
    for control in THREE {
        // Inside the macro and in the lines with a slash the values are known.
        let main = "/G65 P9100 Z-1.\n/G1 Z#100\n";
        let written = "G1 Z-1. F100.\nG1 Z-1.\n";
        let o = go(control, main, macros);
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(path(&o), path(&go(control, written, "")), "{control}");
        let main = "#100=-3.\n/G65 P9100 Z-1.\nG1 Z#100 F100.\n";
        refused(control, main, macros, "macro", "starts with /");
        // The local variables of the caller are its own again, with the switch on or off.
        let main = "#26=-2.\n/G65 P9100 Z-1.\nG1 Z#26\n";
        same(control, main, macros, "G1 Z-1. F100.\nG1 Z-2.\n");
    }
}

#[test]
fn what_the_reports_say() {
    // Haas has the macro in a file of its own (96-8210 p.345).
    let macros = "O9100\nG1 Z#26 F100.\nM99\n";
    let o = go("haas", "G65 P9100 Z-1.\n", macros);
    let own = o.report.issues.iter().find(|i| i.rule == "subprogram-file");
    assert!(own.unwrap().text.starts_with("G65 calls a program"));
    // No fact says if a value is rounded on its way into the macro.
    for (control, count) in [("fanuc", 1), ("haas", 1), ("centroid", 0)] {
        let o = go(control, "G65 P9100 X[10./3.] Z-1.\n", macros);
        assert_eq!(errors(&o), [], "{control}");
        let warned = rules(&o).iter().filter(|r| r.0 == "macro-rounding").count();
        assert_eq!(warned, count, "{control}");
    }
    for control in THREE {
        let o = gcode_sim::run("M30\n", "t.nc", None, &config(control)).unwrap();
        let mut sources = o.report.control_sources.iter();
        assert!(sources.any(|s| s.contains("G65 P with L")), "{control}");
    }
}

#[test]
fn cutter_compensation_over_a_macro_call_is_an_error() {
    let macros = "O9100\nG1 X#24\nM99\n";
    for control in THREE {
        let main = "G1 Z-1. F100.\nG41 D1 G1 X5. Y5.\nG65 P9100 X9.\nG40 G1 X0. Y0.\n";
        let o = go(control, main, macros);
        assert!(!o.report.pass, "{control}: {:?}", o.report.issues);
    }
}
