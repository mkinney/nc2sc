//! Text after the end of a SINUMERIK program (#5): a subprogram that is first in the file must not
//! drop the main program in silence. The programs are written by hand for these tests.

mod common;

use common::{h, rules, run};
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::Severity;

const CUT: &str = "G17 G710 G90\nT1 M6\nS5000 M3\nG0 X-10. Y0. Z5.\nG1 Z-1. F100.\n";

/// The errors of a program, and its number of moves.
fn errors(text: &str) -> (Vec<(&'static str, usize)>, usize) {
    let p = interpret(
        text,
        &Dialect::by_name("sinumerik").unwrap(),
        &Options::default(),
    );
    let bad = p.issues.iter().filter(|i| i.severity == Severity::Error);
    (bad.map(|i| (i.rule, i.line)).collect(), p.moves.len())
}

#[test]
fn a_main_program_after_a_subprogram_is_an_error() {
    let text = format!("%_N_SUB_SPF\n{CUT}X-5.\nM17\n%_N_MAIN_MPF\n{CUT}X10.\nM30\n");
    let o = run("sinumerik", &text, None);
    // The main program is not cut, and the run says where it starts.
    assert!(h(&o.dexel, 10.0, 0.0).abs() < 1e-6);
    assert!(!o.report.pass);
    let after = rules(&o).into_iter().filter(|r| r.0 == "after-end").count();
    assert_eq!((after, o.report.errors), (1, 1), "{:?}", o.report.issues);
    assert_eq!(errors(&text).0, [("after-end", 10)]);
}

#[test]
fn any_text_after_each_end_code_is_one_error() {
    for end in ["M2", "M17", "M30", "X1 M30"] {
        for more in ["G1 X5\nX6", "TRANS X5", "N10", "\n; a comment\n%\nM30"] {
            let (found, moves) = errors(&format!("{CUT}{end}\n{more}\n"));
            let line = 7 + more
                .lines()
                .take_while(|l| !l.starts_with(['G', 'T', 'N', 'M']))
                .count();
            assert_eq!(found, [("after-end", line)], "{end}, {more}");
            assert_eq!(moves, 2 + usize::from(end.starts_with('X')), "{end}");
        }
    }
}

#[test]
fn blank_lines_comments_and_percent_after_the_end_are_clean() {
    for more in [
        "",
        "\n\n",
        "%\n",
        "\n; the end\n  %\n;\n",
        "%_N_NEXT_MPF\n; empty\n",
    ] {
        assert_eq!(errors(&format!("{CUT}M30\n{more}")).0, [], "{more:?}");
    }
}

/// A `%` line is a header only with a name and nothing more: text after the name may be a move.
#[test]
fn a_percent_line_with_more_than_a_name_is_not_skipped() {
    for first in ["% G0 X50.", "%_N_A_MPF G17 G70"] {
        let (found, _) = errors(&format!("{first}\n{CUT}X10.\nM30\n"));
        assert_eq!(found, [("macro", 1)], "{first}");
    }
    let (found, _) = errors(&format!("{CUT}M30\n% G1 X10.\n"));
    assert_eq!(found, [("after-end", 7)]);
    for first in [
        "%",
        "%100",
        "%_N_A_MPF",
        "%_N_A_MPF ; text",
        "%_N_A_MPF\n%100",
    ] {
        assert_eq!(
            errors(&format!("{first}\n{CUT}X10.\nM30\n")).0,
            [],
            "{first}"
        );
    }
}
