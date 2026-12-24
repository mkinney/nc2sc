//! Subprograms (#9): a program with M98, M97 or O-word calls cuts the same part as the same moves
//! written out, and a call that cannot be followed fails the run. Our own short programs.

mod common;

use common::{config, h, rules, run};
use gcode_sim::Outcome;
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{MoveKind, Options, Program, interpret, interpret_up_to};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X-10. Y0. Z5.\n";
/// One hole at the place where the tool is, then 10 mm on in X.
const HOLE: &str = "G90 G1 Z-2. F300\nG0 Z5.\nG91 X10.\n";

fn moves(control: &str, text: &str) -> Program {
    let o = Options {
        chord_mm: 0.002,
        ..Options::default()
    };
    interpret(text, &Dialect::by_name(control).unwrap(), &o)
}

/// The moves without their line numbers.
fn path(p: &Program) -> Vec<(MoveKind, [Option<f64>; 3], [f64; 3])> {
    p.moves.iter().map(|m| (m.kind, m.from, m.to)).collect()
}

fn subprogram_errors(o: &Outcome) -> Vec<&str> {
    let issues = o.report.issues.iter();
    issues
        .filter(|i| i.rule == "subprogram")
        .map(|i| i.text.as_str())
        .collect()
}

#[test]
fn a_hole_pattern_in_a_subprogram_is_the_pattern_written_out() {
    let flat = format!("{HEAD}{HOLE}{HOLE}{HOLE}G90 G0 Z20.\nM30\n");
    let tail = "G90 G0 Z20.\nM30\n";
    for (control, text) in [
        (
            "fanuc",
            format!("%\nO0001\n{HEAD}M98 P1000 L3\n{tail}O1000\n{HOLE}M99\n%\n"),
        ),
        (
            "fanuc",
            format!("O0001\n{HEAD}M98 P31000\n{tail}O1000\n{HOLE}M99\n"),
        ),
        (
            "haas",
            format!("O0001\n{HEAD}M97 P100 L3\n{tail}N100\n{HOLE}M99\n"),
        ),
        (
            "haas",
            format!("O0001\n{HEAD}M98 P1000 L3\n{tail}O1000\n{HOLE}M99\n"),
        ),
        (
            "linuxcnc",
            format!("{HEAD}M98 P100 L3\n{tail}O100\n{HOLE}M99\n"),
        ),
        (
            "tormach",
            format!("{HEAD}M98 P100 Q3\n{tail}O100\n{HOLE}M99\n"),
        ),
        (
            "centroid",
            format!("O9100\n{HOLE}M99\n{HEAD}M98 P9100 L3\n{tail}"),
        ),
        (
            "linuxcnc",
            format!("o100 sub\n{HOLE}o100 endsub\n{HEAD}o100 call\no100 call\nO100 CALL\n{tail}"),
        ),
        (
            "tormach",
            format!(
                "o<hole> sub\n{HOLE}o<hole> return\nG0 Z-9.\no<hole> endsub\n{HEAD}o<hole> call\no<hole> call\no<hole> call\n{tail}"
            ),
        ),
    ] {
        let want = run(control, &flat, None);
        assert!(want.report.pass, "{control}: {:?}", want.report.issues);
        let o = run(control, &text, None);
        assert!(o.report.pass, "{control}: {:?}\n{text}", o.report.issues);
        assert_eq!(o.dexel.h, want.dexel.h, "{control}\n{text}");
        assert!((h(&o.dexel, 10.05, 0.05) + 2.0).abs() < 1e-9);
        assert_eq!(path(&moves(control, &text)), path(&moves(control, &flat)));
    }
}

#[test]
fn a_nested_subprogram_goes_back_to_its_caller() {
    // Two rows of two holes: the row is a subprogram that calls the hole.
    let row = format!("M98 P2000 L2\nG91 G0 X-20. Y8.\nM99\nO2000\n{HOLE}M99\n");
    let text = format!("O1\n{HEAD}M98 P1000 L2\nG90 G0 Z20.\nM30\nO1000\n{row}");
    let step = "G91 G0 X-20. Y8.\n";
    let flat = format!("{HEAD}{HOLE}{HOLE}{step}{HOLE}{HOLE}{step}G90 G0 Z20.\nM30\n");
    let p = moves("fanuc", &text);
    assert_eq!(path(&p), path(&moves("fanuc", &flat)));
    // One call of the main program, at line 6, holds all but the first and the last move.
    assert_eq!(p.subs, [(1..p.moves.len() - 1, 6)]);
    assert!(run("fanuc", &text, None).report.pass);
}

#[test]
fn a_subroutine_may_call_one_that_the_main_program_has_passed() {
    let sub = |n: u32, body: &str| format!("o{n} sub\n{body}o{n} endsub\n");
    let (row, hole) = (sub(1, "o2 call\no2 call\n"), sub(2, HOLE));
    let tail = format!("{HEAD}o1 call\nG90 G0 Z20.\nM2\n");
    assert!(
        run("linuxcnc", &format!("{row}{hole}{tail}"), None)
            .report
            .pass
    );
    // The definition is below the call of the main program.
    let o = run("linuxcnc", &format!("{hole}{tail}{row}"), None);
    assert!(subprogram_errors(&o)[0].contains("not before the call"));
}

#[test]
fn modes_and_cycles_stay_in_force_through_a_call() {
    let text = format!(
        "O1\n{HEAD}G99 G81 X-10. Y0. Z-2. R1. F100\nM98 P1000\nG80\nG0 Z20.\nM30\nO1000\nX0.\nX10.\nM99\n"
    );
    let o = run("fanuc", &text, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    for x in [-9.95, 0.05, 10.05] {
        assert!((h(&o.dexel, x, 0.05) + 2.0).abs() < 1e-9, "{x}");
    }
    // Modes in the block of the call: run, with a warning.
    let text = format!("O1\n{HEAD}G91 M98 P1000\nG90 G0 Z20.\nM30\nO1000\nG1 Z-6. F100\nM99\n");
    let o = run("fanuc", &text, None);
    assert!(o.report.pass && rules(&o).contains(&("call-with-modes", 6)));
    assert!((h(&o.dexel, -9.95, 0.05) + 1.0).abs() < 1e-9);
}

#[test]
fn a_move_in_the_block_of_m99_runs_before_the_return() {
    let text = format!("O1\n{HEAD}M98 P1000\nM30\nO1000\nG1 Z-3. F100 M99\n");
    let o = run("fanuc", &text, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert!((h(&o.dexel, -9.95, 0.05) + 3.0).abs() < 1e-9);
}

#[test]
fn a_call_that_cannot_be_followed_fails_the_run() {
    let nest = |n: u32| {
        // O1 calls O101, that calls O102, up to O100+n.
        let mut s = format!("O1\n{HEAD}M98 P101\nM30\n");
        for i in 1..=n {
            let call = if i < n {
                format!("M98 P{}\n", 101 + i)
            } else {
                String::new()
            };
            s.push_str(&format!("O{}\n{call}M99\n", 100 + i));
        }
        s
    };
    let end = "G0 Z20.\nM30\n";
    for (control, text, why) in [
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}"),
            "is not in this program",
        ),
        (
            "haas",
            format!("O1\n{HEAD}M97 P100\n{end}"),
            "is not in this program",
        ),
        (
            "linuxcnc",
            format!("{HEAD}o9 call\n{end}"),
            "is not in this program",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}O1000\nM98 P1000\nM99\n"),
            "calls itself",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}O1000\nM98 P1\nM99\n"),
            "calls itself",
        ),
        (
            "haas",
            format!("O1\n{HEAD}M97 P7\n{end}N7\nM97 P8\nM99\nN8\nM97 P7\nM99\n"),
            "calls itself",
        ),
        ("fanuc", nest(6), "more than 5"),
        ("haas", nest(10), "more than 9"),
        ("linuxcnc", nest(11), "more than 10"),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}O1000\nM99\nO1000\nM99\n"),
            "2 lines start",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}O1000\nG0 Z6.\n"),
            "has no return",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}O1000\nG0 Z6.\nO2000\nM99\n"),
            "has no return",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P1000\n{end}O1000\nG0 Z6.\n%\nM99\n"),
            "has no return",
        ),
        (
            "fanuc",
            format!("%\nO1\n{HEAD}M98 P1000\n{end}%\nO1000\nM99\n"),
            "is not in this program",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}G0 Z20.\nO1000\nM99\n"),
            "runs on into O1000",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}G0 Z20.\nM99\n"),
            "in the main program",
        ),
        (
            "haas",
            format!("O1\n{HEAD}M97 P7\n{end}N7\nM99 P3\n"),
            "a jump",
        ),
        (
            "linuxcnc",
            format!("O100\nM99\n{HEAD}M98 P100\n{end}"),
            "in the main program",
        ),
        (
            "centroid",
            format!("{HEAD}M98 P9100\n{end}O9100\nM99\n"),
            "not before the call",
        ),
        (
            "centroid",
            format!("O9100\nG0 Z6.\n{HEAD}M98 P9100\n{end}"),
            "has no M99",
        ),
        (
            "linuxcnc",
            format!("o9 sub\no9 endsub\n{HEAD}M98 P100\n{end}O100\nM99\n"),
            "do not mix",
        ),
        (
            "linuxcnc",
            format!("o9 sub\nM99\no9 endsub\n{HEAD}o9 call\n{end}"),
            "do not mix",
        ),
        ("linuxcnc", format!("o9 sub\n{HEAD}{end}"), "has no endsub"),
        (
            "linuxcnc",
            format!("o9 sub\no8 sub\no8 endsub\no9 endsub\n{HEAD}{end}"),
            "defined inside",
        ),
        (
            "linuxcnc",
            format!("{HEAD}o9 endsub\n{end}"),
            "no subroutine of that name",
        ),
        (
            "linuxcnc",
            format!("o9 sub\no8 return\no9 endsub\n{HEAD}o9 call\n{end}"),
            "no subroutine of that name",
        ),
    ] {
        let o = run(control, &text, None);
        let e = subprogram_errors(&o);
        assert!(
            e.iter().any(|t| t.contains(why)),
            "{control}: {why}: {e:?}\n{text}"
        );
        assert!(!o.report.pass, "{control}: {why}");
    }
    // At the limit of the control, the calls run.
    for (control, n) in [("fanuc", 5), ("haas", 9), ("linuxcnc", 10)] {
        let o = run(control, &nest(n), None);
        assert!(o.report.pass, "{control}: {:?}", o.report.issues);
    }
}

#[test]
fn what_a_subroutine_would_compute_stays_an_error() {
    let text =
        format!("o9 sub\nG1 Z[ABS[#1]] F100\nM73\no9 endsub\n{HEAD}o9 call [-2]\nG0 Z20.\nM2\n");
    let o = run("linuxcnc", &text, None);
    assert!(rules(&o).contains(&("macro", 2)) && rules(&o).contains(&("not-simulated", 3)));
    let o = run(
        "linuxcnc",
        &format!("{HEAD}o9 repeat [3]\nG0 Z4.\no9 endrepeat\nM2\n"),
        None,
    );
    assert!(rules(&o).contains(&("macro", 5)));
}

#[test]
fn a_haas_m98_warns_that_the_control_may_have_another_program() {
    let text = format!("O1\n{HEAD}M98 P1000\nG0 Z20.\nM30\nO1000\nM99\n");
    let o = run("haas", &text, None);
    assert!(o.report.pass && rules(&o).contains(&("subprogram-file", 6)));
}

#[test]
fn repeats_of_repeats_end_with_an_error() {
    // 9999 to the power 5 lines: far more than any program.
    let mut text = format!("O1\n{HEAD}M98 P101 L9999\nM30\n");
    for i in 101..105 {
        text.push_str(&format!("O{i}\nM98 P{} L9999\nM99\n", i + 1));
    }
    text.push_str("O105\n(a comment that makes the line longer, so that the test is quick)\nM99\n");
    let o = run("fanuc", &text, None);
    assert_eq!(rules(&o).iter().filter(|r| r.0 == "too-large").count(), 1);
    assert!(!o.report.pass);
    // The cap on the moves ends a run inside a subprogram too, and the call is still closed.
    let text = format!("O1\n{HEAD}M98 P1000 L9999\nM30\nO1000\n{HOLE}M99\n");
    let o = Options::default();
    let p = interpret_up_to(&text, &Dialect::by_name("fanuc").unwrap(), &o, 10);
    assert_eq!((p.moves.len(), p.subs), (10, vec![(1..10, 6)]));
}

#[test]
fn a_program_with_too_many_subprograms_is_an_error() {
    let mut text = format!("O1\n{HEAD}");
    for i in 0..=10_000 {
        text.push_str(&format!("M97 P{}\n", i + 100));
    }
    text.push_str("M30\n");
    let o = run("haas", &text, None);
    assert!(subprogram_errors(&o)[0].contains("more than 10000 subprograms"));
}

#[test]
fn the_report_names_the_source_of_the_call_rules() {
    for control in ["linuxcnc", "tormach", "fanuc", "centroid", "haas"] {
        let o = gcode_sim::run("G21\nM30\n", "t.nc", None, &config(control)).unwrap();
        assert!(
            o.report.control_sources.iter().any(|s| s.contains("M98")),
            "{control}"
        );
    }
}

#[test]
fn a_tool_comment_in_a_subprogram_that_is_not_called_still_counts() {
    // T8 is called a drill and a tap: no angle is assumed for it (#54).
    let mut cfg = config("linuxcnc");
    cfg.assumed.drill = Some(118.0);
    let main = "G21 G90\n(T8 drill - DRILL D6)\nT8 M6\nM3\nG0 X0 Y0 Z5\nG1 Z-1 F100\nG0 Z5\nM2\n";
    let mut run = |control: &str, text: String| {
        cfg.control = control.into();
        gcode_sim::run(&text, "t.nc", None, &cfg).unwrap()
    };
    assert!(run("linuxcnc", main.to_string()).report.pass);
    for (control, text) in [
        ("linuxcnc", format!("o9 sub\n(tap T8)\no9 endsub\n{main}")),
        ("centroid", format!("O9100\n(tap T8)\nM99\n{main}")),
    ] {
        let o = run(control, text);
        assert!(!o.report.pass, "{control}");
        assert!(
            rules(&o).iter().any(|r| r.0 == "tool-comments-disagree"),
            "{control}"
        );
    }
}
