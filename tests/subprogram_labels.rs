//! Subprograms (#9): the numbers and labels that a control takes, also for a subprogram that is
//! not called or that L0 skips. Our own short programs.

mod common;

use common::run;
use gcode_sim::Outcome;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X-10. Y0. Z5.\n";
const CUT: &str = "G1 Z-2. F300\nG0 Z5.\n";
const END: &str = "G0 Z20.\nM30\n";

fn fails_with(o: &Outcome, why: &str) -> bool {
    let mut issues = o.report.issues.iter();
    !o.report.pass && issues.any(|i| i.rule == "subprogram" && i.text.contains(why))
}

fn check(control: &str, text: &str, why: Option<&str>) {
    let o = run(control, text, None);
    let good = why.map_or(o.report.pass, |w| fails_with(&o, w));
    assert!(good, "{control}: {why:?}: {:?}\n{text}", o.report.issues);
}

#[test]
fn a_haas_call_takes_a_number_up_to_99999() {
    for (n, why) in [(99_999, None), (100_000, Some("99999"))] {
        let m97 = format!("{HEAD}{CUT}M97 P{n}\n{END}N{n}\nM99\n");
        let m98 = format!("{HEAD}{CUT}M98 P{n}\n{END}O{n}\nM99\n");
        check("haas", &m97, why);
        check("haas", &m98, why);
    }
}

#[test]
fn a_pathpilot_label_has_at_most_five_digits() {
    let long = Some("five digits");
    for (label, why) in [("00009", None), ("000009", long), ("100000", long)] {
        let called = format!("o{label} sub\no{label} endsub\n{HEAD}o{label} call\n{CUT}{END}");
        let not_called = format!("o{label} sub\no{label} endsub\n{HEAD}{CUT}{END}");
        let number = format!("{HEAD}{CUT}M98 P{label}\n{END}O{label}\nM99\n");
        let word = format!("{HEAD}{CUT}M98 O{label}\n{END}o{} sub\nM99\n", &label[1..]);
        check("tormach", &called, why);
        check("tormach", &not_called, why);
        check("tormach", &number, why);
        if label != "100000" {
            check("tormach", &word, why);
        }
        // LinuxCNC has no such limit in the facts.
        check("linuxcnc", &called, None);
    }
    // A name is not a number, and a comment is not a label.
    let text = format!("(o000009 sub)\no<n1234567> sub\no<n1234567> endsub\n{HEAD}{CUT}{END}");
    check("tormach", &text, None);
}

#[test]
fn a_label_is_defined_once_even_when_it_is_not_called() {
    let twice = Some("defined twice");
    for control in ["linuxcnc", "tormach"] {
        let sub = |a: &str, b: &str| {
            format!("%\no{a} sub\no{a} endsub\no{b} sub\no{b} endsub\n{HEAD}{CUT}{END}%\n")
        };
        check(control, &sub("9", "10"), None);
        check(control, &sub("9", "9"), twice);
        check(control, &sub("9", "0009"), twice);
        check(control, &sub("<a b>", "<AB>"), twice);
        // Programs below the end, for M98.
        let text = format!("{HEAD}{CUT}{END}O9\nM99\nO9\nM99\n");
        check(control, &text, twice);
        // Text after the closing `%` is not a part of the program.
        let text = format!("(a)\n%\no9 sub\no9 endsub\n{HEAD}{CUT}{END}%\no9 sub\no9 endsub\n");
        let o = run(control, &text, None);
        assert!(!fails_with(&o, ""), "{:?}", o.report.issues);
    }
    // On PathPilot `O9` and `o9 sub` are the same label.
    let text = format!("{HEAD}{CUT}{END}O9\nM99\no9 sub\nM99\n");
    check("tormach", &text, twice);
}

#[test]
fn a_linuxcnc_m98_with_l0_does_not_mix_with_o_word_subroutines() {
    let text = |sub: &str, l: u32| format!("{sub}{HEAD}{CUT}M98 P2 L{l}\nG0 Z20.\nM2\nO2\nM99\n");
    let sub = "o1 sub\no1 endsub\n";
    check("linuxcnc", &text(sub, 0), Some("do not mix"));
    check("linuxcnc", &text(sub, 1), Some("do not mix"));
    check("linuxcnc", &text("", 0), None);
}
