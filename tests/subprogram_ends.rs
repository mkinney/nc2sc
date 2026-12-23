//! Subprograms (#9): what must not end a run, or go out of it, in silence. Our own short programs.

mod common;

use common::{rules, run};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X-10. Y0. Z5.\n";

#[test]
fn the_end_of_the_program_does_not_hide_a_missing_return_or_a_bad_call() {
    let end = "G0 Z20.\nM30\n";
    for (control, text, why) in [
        (
            "linuxcnc",
            format!("{HEAD}M98 P9\nG0 Z-9.\nM30\nO9\nM30\n"),
            "M30 inside O9",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P9\n{end}O9\nM98 P8\nM99\nO8\nM2\n"),
            "M30 inside O8",
        ),
        (
            "fanuc",
            format!("O1\n{HEAD}M98 P9\n{end}O9\nM99 M30\n"),
            "M30 inside O9",
        ),
        (
            "linuxcnc",
            format!("o9 sub\nM2\no9 endsub\n{HEAD}o9 call\n{end}"),
            "M30 inside o9 sub",
        ),
        ("linuxcnc", format!("{HEAD}M98 P9 M30\n"), "another M code"),
        (
            "fanuc",
            format!("O1\n{HEAD}M99 M30\n"),
            "in the main program",
        ),
    ] {
        let o = run(control, &text, None);
        let mut issues = o.report.issues.iter();
        assert!(
            issues.any(|i| i.rule == "subprogram" && i.text.contains(why)),
            "{control}: {why}: {:?}\n{text}",
            o.report.issues
        );
        assert!(!o.report.pass, "{control}: {why}");
    }
}

#[test]
fn a_move_on_the_line_of_a_call_is_not_lost() {
    for line in ["o9 call [1] G0 Z-9.", "o9 call [1 G0 Z-9.]"] {
        let text = format!("o9 sub\nG0 Z5.\no9 endsub\n{HEAD}{line}\nG0 Z20.\nM2\n");
        let o = run("linuxcnc", &text, None);
        assert!(
            !o.report.pass && rules(&o).contains(&("macro", 8)),
            "{line}"
        );
    }
    let text = format!("o9 sub\nG0 Z5.\no9 endsub\n{HEAD}o9 call [1] [-2.5]\nG0 Z20.\nM2\n");
    assert!(run("linuxcnc", &text, None).report.pass);
}
