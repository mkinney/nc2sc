//! Text of a program that the reader left out with no message (#204): a second block after a `;`,
//! also below the end of the program, a comment that runs on over the next lines on FANUC, and a
//! line with no letter below the closing `%`.
//! Provenance: our own programs; the rules and their pages are in `src/second_block.rs`.

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity::{self, Error, Warning};

/// Lines 1 to 4.
const HEAD: &str = "G21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 X10. Y0. Z5.\n";
/// A `;` is no comment there.
const NO_COMMENT: [&str; 2] = ["fanuc", "haas"];
/// No page at hand says what a `;` does.
const SILENT: [&str; 4] = ["mach3", "mach4", "mazak", "grbl"];
/// A page says that a `;` starts a comment.
const COMMENT: [&str; 4] = ["linuxcnc", "tormach", "centroid", "grblhal"];

const RULE: &str = "second-block";
const NIL: Vec<usize> = Vec::new();

fn found(o: &Outcome, severity: Severity) -> Vec<usize> {
    let issues = o.report.issues.iter();
    let own = issues.filter(|i| i.rule == RULE && i.severity == severity);
    own.map(|i| i.line).collect()
}

/// The lines with this error and with this warning. The first of `lines` is line 5.
fn of(control: &str, lines: &str) -> [Vec<usize>; 2] {
    let o = run(control, &format!("{HEAD}{lines}\nM30\n"), None);
    [found(&o, Error), found(&o, Warning)]
}

#[test]
fn the_program_of_the_issue_fails() {
    let program = "O1\nG21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\nG1 Z-1. F100. ; GOTO 10\nX5.\n\
                   N10 Y5.\nG0 Z5.\nM30\n";
    for control in NO_COMMENT {
        let o = run(control, program, None);
        assert_eq!(found(&o, Error), [6], "{control}");
        assert!(!o.report.pass, "{control}");
    }
}

#[test]
fn words_after_a_semicolon_are_no_comment_on_fanuc_and_haas() {
    for text in [
        "G0 X1. ; G0 X2.",
        "G0 X1. ;G0X2.",
        "G0 X1.; (back) x 2.",
        "G0 X1. ;; M30",
        "; G0 X2.",
        "G0 X1. (a ; b) ; Y-1.",
        "G0 X1. ; #1=5.",
        "G0 X1. ; X[1+1]",
        "G0 X1. ; IF [1 EQ 1] GOTO 10",
        "M9 ; GOTO10",
        "M9 ; WHILE [#1 LT 2] DO1",
        "M9 ; END1",
        "M9 ; %",
        "M9 ; :1234",
        // Without the `;` the number goes on: X15.
        "G0 X1 ; 5",
        "G0 X1. ; .5",
        // A tool number in a comment is a T word there.
        "M9 ; change to T2",
    ] {
        for control in NO_COMMENT {
            assert_eq!(of(control, text), [vec![5], vec![]], "{control}: {text}");
        }
        for control in SILENT {
            assert_eq!(of(control, text), [vec![], vec![5]], "{control}: {text}");
        }
        for control in COMMENT {
            assert_eq!(of(control, text), [NIL, NIL], "{control}: {text}");
        }
    }
}

#[test]
fn other_text_after_a_semicolon_is_one_warning_on_fanuc_and_haas() {
    for text in [
        "M9 ; rough the pocket",
        "; ---- pocket 2 ----",
        "M9 ; pass no. 2",
        "; 5 mm deep",
        "; ==== bore ====",
    ] {
        for control in NO_COMMENT {
            let two = format!("{text}\n{text}");
            assert_eq!(of(control, &two), [vec![], vec![5]], "{control}: {text}");
        }
        for control in SILENT.iter().chain(&COMMENT) {
            assert_eq!(of(control, text), [NIL, NIL], "{control}: {text}");
        }
    }
}

#[test]
fn a_semicolon_with_nothing_or_a_comment_after_it_has_no_finding() {
    for text in [
        "G0 X1. ;",
        "G0 X1. ; ",
        "G0 X1. ;;",
        ";",
        "G0 X1. ; (G0 X2.)",
        "G0 X1. (; G0 X2.)",
    ] {
        for control in NO_COMMENT.iter().chain(&SILENT).chain(&COMMENT) {
            assert_eq!(of(control, text), [NIL, NIL], "{control}: {text}");
        }
    }
    // The comments of Mach3 (Using Mach3Mill p.116).
    for text in ["G0 X1. // G0 X2.", "% G0 X2.", "G0 X1. // a ; G0 X2."] {
        assert_eq!(of("mach3", text), [NIL, NIL], "{text}");
    }
}

#[test]
fn a_line_that_runs_more_than_once_is_reported_once() {
    let program = format!("O1\n{HEAD}M98 P2 L3\nM30\nO2\nG0 X1. ; G0 X2.\nM99\n");
    for control in NO_COMMENT {
        assert_eq!(
            found(&run(control, &program, None), Error),
            [9],
            "{control}"
        );
    }
}

#[test]
fn a_block_after_a_semicolon_below_the_end_is_reported() {
    for end in ["M30\n; G0 X2.\n", "M30\n%\nM5 ; G0 X2.\n"] {
        let program = format!("{HEAD}{end}");
        let line = program.lines().count();
        for control in NO_COMMENT {
            let o = run(control, &program, None);
            assert_eq!(found(&o, Error), [line], "{control}: {end}");
        }
    }
    // The program ends with a `%` and no M30.
    let program = format!("%\n{HEAD}G0 Z9.\n%\n; G0 X2.\n");
    for control in NO_COMMENT {
        assert_eq!(
            found(&run(control, &program, None), Error),
            [8],
            "{control}"
        );
    }
}

fn rule_lines(o: &Outcome, rule: &str, severity: Severity) -> Vec<usize> {
    let issues = o.report.issues.iter();
    let own = issues.filter(|i| i.rule == rule && i.severity == severity);
    own.map(|i| i.line).collect()
}

/// FANUC B-62684EN/02 p.59: a comment goes on to its `)`, over the end of the block too.
#[test]
fn an_open_comment_is_an_error_on_fanuc() {
    let program = format!("{HEAD}(slot\nG0 Z9.\n(end)\nM30\n");
    let fanuc = run("fanuc", &program, None);
    assert_eq!(rule_lines(&fanuc, "comment-open", Error), [5]);
    // No page for the others.
    for control in ["haas", "centroid", "mach4", "mazak"] {
        let o = run(control, &program, None);
        assert_eq!(rule_lines(&o, "comment-open", Error), NIL, "{control}");
        assert_eq!(rule_lines(&o, "comment-open", Warning), [5], "{control}");
    }
}

/// The target of a jump can be in a comment that opens in a line that the jump goes past (#211).
#[test]
fn an_open_comment_in_a_line_that_is_not_run_is_an_error_on_fanuc() {
    let jump = |n: u8| {
        format!(
            "O1\n{HEAD}#1={n}\nIF [#1 EQ 1] GOTO 10\n(ROUGHING\nN10 G0 X1.\nG1 Z-1. F100.\nG0 Z5.\nM30\n"
        )
    };
    for n in [1, 2] {
        let o = run("fanuc", &jump(n), None);
        assert_eq!(rule_lines(&o, "comment-open", Error), [8], "#1={n}");
        assert!(!o.report.pass);
    }
    // With the bracket the program is right.
    let o = run("fanuc", &jump(1).replace("(ROUGHING", "(ROUGHING)"), None);
    assert_eq!(rule_lines(&o, "comment-open", Error), NIL);
    assert!(o.report.pass, "{:?}", o.report.issues);
    // No page says that the comment goes on over the next lines on Haas.
    let o = run("haas", &jump(1), None);
    assert_eq!(rule_lines(&o, "comment-open", Error), NIL);
    // A subprogram that nothing calls, and a line that runs three times.
    for (calls, line) in [("", 8), ("M98 P2 L3\n", 9)] {
        let program = format!("O1\n{HEAD}{calls}M30\nO2\n(slot\nM99\n");
        let o = run("fanuc", &program, None);
        assert_eq!(rule_lines(&o, "comment-open", Error), [line], "{calls}");
    }
}

/// A `(` after a `;` that is no comment opens one all the same.
#[test]
fn an_open_comment_after_a_semicolon_is_reported() {
    let program = format!("{HEAD}M9 ; (slot\nG0 Z9.\nM30\n");
    let fanuc = run("fanuc", &program, None);
    assert_eq!(rule_lines(&fanuc, "comment-open", Error), [5]);
    let haas = run("haas", &program, None);
    assert_eq!(rule_lines(&haas, "comment-open", Warning), [5]);
    let linuxcnc = run("linuxcnc", &program, None);
    assert_eq!(rule_lines(&linuxcnc, "comment-open", Error), NIL);
}

#[test]
fn a_line_with_no_letter_below_the_closing_percent_is_program_text() {
    for control in ["fanuc", "haas", "centroid", "linuxcnc", "tormach"] {
        let p = |last: &str| format!("%\n{HEAD}G0 Z9.\n%\n{last}\n");
        let o = run(control, &p("12.5"), None);
        assert_eq!(rule_lines(&o, "after-end", Error), [8], "{control}");
        for nothing in ["", "%", "(12.5)", "\u{1a}"] {
            let o = run(control, &p(nothing), None);
            assert_eq!(rule_lines(&o, "after-end", Error), NIL, "{control}");
        }
    }
}

/// The command line says so, and its exit status is 1.
#[test]
fn the_command_line_fails() {
    let dir = std::env::temp_dir().join(format!("gcode-sim-204-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("part.nc");
    let tools = dir.join("tools.txt");
    std::fs::write(&tools, common::TABLE).unwrap();
    for control in NO_COMMENT {
        for (line, code) in [("G0 X12. ; G0 X-20.", 1), ("G0 X12. ;", 0)] {
            std::fs::write(&file, format!("{HEAD}{line}\nM30\n")).unwrap();
            let out = std::process::Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
                .arg(&file)
                .args(["--control", control, "--stock", "40,40,10"])
                .arg("--tools")
                .arg(&tools)
                .args(["--format", "brief", "--out"])
                .arg(&dir)
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&out.stdout);
            assert_eq!(out.status.code(), Some(code), "{control}: {line}\n{text}");
            assert_eq!(text.contains("G0 X-20."), code == 1, "{control}\n{text}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Okuma has a reader of its own: it refuses the line (#8), and is not changed here.
#[test]
fn okuma_refuses_a_semicolon_and_an_open_comment() {
    for line in ["G0 X1. ; G0 X2.", "; G0 X2.", "G0 X1. (a G0 X2."] {
        let o = run("okuma", &format!("{HEAD}{line}\nM30\n"), None);
        let errors = o.report.issues.iter();
        let mut errors = errors.filter(|i| i.severity == Error && i.line == 5);
        assert!(errors.next().is_some(), "{line}");
    }
}
