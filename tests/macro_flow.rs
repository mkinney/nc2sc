//! IF, GOTO and WHILE on FANUC and Haas (#202): a program with them cuts what the written-out one
//! cuts, a loop with no end stops, and a jump that is in doubt fails the run and is not guessed.
//! Provenance: our own hand-written programs; the control facts are named in `src/flow.rs`.

mod common;

use common::{rules, run};
use gcode_sim::Outcome;
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, interpret_up_to};
use gcode_sim::issue::Severity;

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

fn errors(o: &Outcome) -> Vec<(&'static str, usize, &str)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line, i.text.as_str()))
        .collect()
}

/// Both run with no error and give the same moves.
fn same(control: &str, with: &str, written: &str) {
    let (a, b) = (go(control, with), go(control, written));
    assert_eq!(errors(&a), [], "{control}\n{with}");
    assert_eq!(errors(&b), [], "{control}\n{written}");
    assert_eq!(path(&a), path(&b), "{control}\n{with}");
}

/// The run fails with a `macro` error on that line of the body, and its text has `why`.
fn refused(control: &str, body: &str, line: usize, why: &str) {
    let o = go(control, body);
    let found = errors(&o)
        .iter()
        .any(|e| e.0 == "macro" && e.1 == line + 5 && e.2.contains(why));
    assert!(
        found && !o.report.pass,
        "{control}: {why}: {:?}\n{body}",
        o.report.issues
    );
}

#[test]
fn a_depth_loop_is_the_written_out_program() {
    let written = "G1 Z-1. F100.\nX10.\nX0.\nG1 Z-2.\nX10.\nX0.\nG1 Z-3.\nX10.\nX0.\n";
    for control in TWO {
        let step = "#1=[#1-1.]\nG1 Z#1 F100.\nX10.\nX0.\n";
        let jump = format!("#1=0.\nN10 {step}IF [#1 GT -3.] GOTO 10\n");
        same(control, &jump, written);
        let whole = format!("#1=0.\nWHILE [#1 GT -3.] DO1\n{step}END1\n");
        same(control, &whole, written);
        // A DO with no WHILE goes on until a jump leaves it.
        let left = format!("#1=0.\nDO2\n{step}IF [#1 LE -3.] GOTO 20\nEND2\nN20\n");
        same(control, &left, written);
        // A loop whose condition is false at once runs no line.
        let none = format!("#1=0.\nWHILE [#1 GT 0.] DO1\n{step}END1\n{written}");
        same(control, &none, written);
    }
}

#[test]
fn a_grid_of_holes_in_two_loops() {
    let with = "#2=0\nWHILE [#2 LT 2] DO1\n#1=0\nWHILE [#1 LT 3] DO2\nG0 X[#1*10.] Y[#2*5.]\n\
                G1 Z-1. F100.\nG0 Z5.\n#1=[#1+1]\nEND2\n#2=[#2+1]\nEND1\n";
    let mut written = String::new();
    for (x, y) in [(0, 0), (10, 0), (20, 0), (0, 5), (10, 5), (20, 5)] {
        written += &format!("G0 X{x}. Y{y}.\nG1 Z-1. F100.\nG0 Z5.\n");
    }
    for control in TWO {
        same(control, with, &written);
        // The numbers may be used again in the next loop.
        same(control, &with.repeat(2), &written.repeat(2));
    }
}

#[test]
fn a_condition_picks_the_lines() {
    let with = "IF [#1 EQ 1] GOTO 100\nG1 Z-1. F100.\nGOTO 200\nN100 G1 Z-2. F100.\nN200 X5.\n";
    for control in TWO {
        same(control, &format!("#1=1\n{with}"), "G1 Z-2. F100.\nX5.\n");
        same(control, &format!("#1=2\n{with}"), "G1 Z-1. F100.\nX5.\n");
        let then = "#2=-1.\nIF [#1 GE 2] THEN #2=-3.\nG1 Z#2 F100.\n";
        same(control, &format!("#1=2\n{then}"), "G1 Z-3. F100.\n");
        same(control, &format!("#1=1\n{then}"), "G1 Z-1. F100.\n");
        // The report says that the run is one way through the program.
        let o = go(control, &format!("#1=1\n{with}"));
        let noted = rules(&o).iter().filter(|r| r.0 == "macro-path").count();
        assert_eq!(noted, 1, "{control}");
    }
}

#[test]
fn a_loop_in_a_macro_and_a_call_in_a_loop() {
    // The number N10 is in both programs: a jump stays in its own.
    let macros = "O9100\nN10 G1 Z#26 F100.\n#26=[#26-1.]\nIF [#26 GE -2.] GOTO 10\nG0 Z5.\nM99\n";
    let main = "#1=0\nN10 G0 X[#1*10.]\nG65 P9100 Z-1.\n#1=[#1+1]\nIF [#1 LT 2] GOTO 10\n";
    let hole = "G1 Z-1. F100.\nZ-2.\nG0 Z5.\n";
    let written = format!("G0 X0.\n{hole}G0 X10.\n{hole}G0 Z5.\n");
    for control in TWO {
        let a = run(
            control,
            &format!("O1\n{HEAD}{main}G0 Z5.\nM30\n{macros}"),
            None,
        );
        let b = run(control, &format!("O1\n{HEAD}{written}M30\n"), None);
        assert_eq!(errors(&a), [], "{control}");
        assert_eq!(path(&a), path(&b), "{control}");
    }
}

#[test]
fn a_jump_with_no_sure_target_is_refused() {
    for control in TWO {
        refused(control, "GOTO 10\n", 1, "no block N10");
        refused(control, "GOTO 10\nN10 X1.\nN010 X2.\n", 1, "2 blocks");
        refused(control, "GOTO 10\n/N10 G0 X1.\n", 1, "not the first word");
        refused(control, "GOTO 10\nG0 X1. N10\n", 1, "not the first word");
        // The place is checked also when this run does not jump.
        refused(control, "#1=1\nIF [#1 EQ 2] GOTO 10\n", 2, "no block N10");
        // A block of another program is no target.
        let text = format!("O1\n{HEAD}GOTO 10\nG0 Z5.\nM30\nO2\nN10 G0 X1.\nM99\n");
        let o = run(control, &text, None);
        assert!(errors(&o)[0].2.contains("no block N10"), "{control}");
    }
}

#[test]
fn a_jump_may_leave_a_loop_and_not_enter_one() {
    let looped = "#1=0\nWHILE [#1 LT 2] DO1\n#1=[#1+1]\nN10 G0 X#1\nN20 END1\n";
    for control in TWO {
        refused(control, &format!("GOTO 10\n{looped}"), 1, "into a loop");
        refused(control, &format!("GOTO 20\n{looped}"), 1, "into a loop");
        refused(
            control,
            &format!("{looped}IF [#1 LT 0] GOTO 10\n"),
            6,
            "into a loop",
        );
        // From one loop into the next one.
        let next = "DO1\nGOTO 30\nEND1\nDO1\nN30 GOTO 40\nEND1\nN40\n";
        refused(control, next, 2, "into a loop");
        // To the end of its own loop, and from the inner loop to the outer one.
        let own = "#1=0\nWHILE [#1 LT 3] DO1\n#1=[#1+1]\nIF [#1 EQ 2] GOTO 20\nG0 X#1\nN20 END1\n";
        same(control, own, "G0 X1.\nG0 X3.\n");
        let outer = "#1=0\nWHILE [#1 LT 2] DO1\nDO2\nG0 X#1\nGOTO 30\nEND2\nN30 #1=[#1+1]\nEND1\n";
        same(control, outer, "G0 X0.\nG0 X1.\n");
    }
}

#[test]
fn loops_that_do_not_pair_are_refused() {
    for control in TWO {
        refused(control, "DO1\nG0 X1.\n", 1, "DO1 on line 6 has no END1");
        refused(control, "G0 X1.\nEND1\n", 2, "END1 on line 7");
        refused(control, "DO1\nDO2\nEND1\nEND2\n", 1, "END1 on line 8");
        refused(control, "DO1\nDO1\nEND1\nEND1\n", 1, "inside another loop");
    }
    // The END is in another program.
    let text = format!("O1\n{HEAD}DO1\nM30\nO2\nEND1\nM99\n");
    let o = run("fanuc", &text, None);
    assert!(errors(&o)[0].2.contains("has no END1"));
}

#[test]
fn a_condition_in_doubt_is_not_guessed() {
    for control in TWO {
        refused(control, "IF [#1 GT 0] GOTO 10\nN10\n", 1, "#1 has no value");
        refused(control, "WHILE [#1 GT 0] DO1\nEND1\n", 1, "#1 has no value");
        refused(
            control,
            "#1=1\n/IF [#1 GT 0] GOTO 10\nN10\n",
            2,
            "starts with /",
        );
        // The value depends on the block delete switch.
        let body = "#1=1\n/#1=2\nIF [#1 EQ 2] GOTO 10\nN10\n";
        refused(control, body, 3, "starts with /");
        // Ten steps of 0.1 are 0.9999999999999999 in a computer.
        let body = "#1=0.\nWHILE [#1 LT 1.] DO1\n#1=[#1+0.1]\nEND1\n";
        refused(control, body, 2, "other way");
        // Later jumps are not run, and nothing repeats: each line is run once.
        let body = "#1=0\nIF [#5 GT 0] GOTO 10\nN10 G0 X1.\n#1=1\nIF [#1 EQ 1] GOTO 10\n";
        let o = go(control, body);
        assert_eq!(o.program.moves.len(), 3, "{control}");
        refused(control, body, 5, "a statement before this one");
        // No variable keeps a value that the lines in doubt may change.
        refused(control, "#1=1.\nGOTO 10\nG0 X#1\n", 3, "#1 has no value");
    }
}

#[test]
fn a_then_that_is_not_read() {
    for control in TWO {
        let body = "#1=1.\nIF [#1 EQ 1] THEN G0 X5.\nG0 Y#1\n";
        refused(control, body, 2, "after THEN");
        // It is no jump, so the next one is still run.
        let body = "#1=1.\nIF [#9 EQ 1] THEN #1=2.\nG0 X#1\nGOTO 10\nG0 Y9.\nN10\n";
        refused(control, body, 2, "#9 has no value");
        refused(control, body, 3, "#1 has no value");
        let o = go(control, body);
        assert!(o.program.moves.iter().all(|m| m.to[1] != 9.0), "{control}");
    }
    // A jump there is not allowed, and what cannot be read is an error, also when it does not run.
    refused(
        "haas",
        "#1=1.\nIF [#1 EQ 2] THEN GOTO 10\nN10\n",
        2,
        "after THEN",
    );
    for text in ["#2=[3 FOO GOTO 10", "#2=3 #3=4", "#2=3/4"] {
        refused(
            "fanuc",
            &format!("#1=1.\nIF [#1 EQ 2] THEN {text}\n"),
            2,
            "after THEN",
        );
    }
    // A condition may stand before a division by a value that is zero.
    let guard = "#1=0\n#2=5.\nIF [#1 NE 0] THEN #2=[10./#1]\nG0 X#2\n";
    for control in TWO {
        same(control, guard, "G0 X5.\n");
    }
    // Haas passes over what follows a false condition.
    let body = "#1=1.\nIF [#1 EQ 2] THEN G0 X5.\nG0 Y#1\n";
    same("haas", body, "G0 Y1.\n");
    refused("fanuc", body, 2, "after THEN");
}

#[test]
fn a_loop_with_no_end_stops() {
    let o = Options::default();
    for control in TWO {
        let d = Dialect::by_name(control).unwrap();
        for body in [
            "N10 GOTO 10\n",
            "DO1\nEND1\n",
            "#1=0\nWHILE [#1 LT 5] DO1\nEND1\n",
        ] {
            let text = format!("O1\n{HEAD}{body}M30\n");
            let p = interpret_up_to(&text, &d, &o, 500);
            let found: Vec<_> = p.issues.iter().filter(|i| i.rule == "too-large").collect();
            assert_eq!(found.len(), 1, "{control}\n{body}");
            assert!(found[0].severity == Severity::Error && found[0].text.contains("500 times"));
        }
        // One that moves ends at the most moves.
        let text = format!("O1\n{HEAD}DO1\nG0 X1.\nX0.\nEND1\nM30\n");
        let p = interpret_up_to(&text, &d, &o, 500);
        assert!(p.issues.iter().any(|i| i.rule == "too-many-moves"));
    }
}

#[test]
fn a_jump_while_compensation_is_on_is_an_error() {
    let body = "G41 D1 G1 X5. F100.\nY10.\nGOTO 10\nN10 Y20.\nG40 X0.\n";
    for control in TWO {
        let o = go(control, body);
        let named = errors(&o).iter().any(|e| e.2.contains("a jump of GOTO"));
        assert!(named, "{control}: {:?}", o.report.issues);
    }
}

#[test]
fn a_call_into_the_middle_of_a_haas_loop() {
    let text = format!("O1\n{HEAD}M97 P50\nG0 Z5.\nM30\nDO1\nN50 G0 X1.\nEND1\nM99\n");
    let o = run("haas", &text, None);
    let found = errors(&o);
    let named = found
        .iter()
        .any(|e| e.2.contains("in the middle of this loop"));
    assert!(named, "{found:?}");
}
