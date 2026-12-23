//! Subprograms (#9): which lines a call may name on each control. Our own short programs.

mod common;

use common::{config, h, rules, run};
use gcode_sim::Outcome;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X-10. Y0. Z5.\n";
const HOLE: &str = "G90 G1 Z-2. F300\nG0 Z5.\nG91 X10.\n";
const END: &str = "G90 G0 Z20.\nM30\n";

fn fails_with(o: &Outcome, why: &str) -> bool {
    let mut issues = o.report.issues.iter();
    !o.report.pass && issues.any(|i| i.rule == "subprogram" && i.text.contains(why))
}

#[test]
fn a_haas_m97_finds_its_block_only_in_the_program_of_the_call() {
    // N7 is in O2 only: the control has no such block in O1.
    let o = run(
        "haas",
        &format!("O1\n{HEAD}M97 P7\n{END}O2\nN7\nM99\n"),
        None,
    );
    assert!(
        fails_with(&o, "N7 is not in this program"),
        "{:?}",
        o.report.issues
    );
    // The same the other way: O2 has no N7 of its own.
    let text = format!("O1\n{HEAD}M98 P2\n{END}N7\nM99\nO2\nM97 P7\nM99\n");
    let o = run("haas", &text, None);
    assert!(
        fails_with(&o, "N7 is not in this program"),
        "{:?}",
        o.report.issues
    );
}

#[test]
fn two_haas_programs_may_have_the_same_block_number() {
    // N7 of O1 calls O2, and that calls its own N7: not a call of itself, and not two targets.
    let text = format!(
        "O1\n{HEAD}M97 P7\n{END}N7\nM98 P2\nM99\nO2\nM97 P7\nM99\nN7\nG1 Z-3. F300\nG0 Z5.\nM99\n"
    );
    let o = run("haas", &text, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert!((h(&o.dexel, -9.95, 0.05) + 3.0).abs() < 1e-9);
    // Twice in one program is still an error.
    let text = format!("O1\n{HEAD}M97 P7\n{END}N7\nM99\nN7\nM99\n");
    assert!(fails_with(&run("haas", &text, None), "2 lines start N7"));
}

#[test]
fn a_pathpilot_m98_runs_an_o_word_sub_that_m99_ends() {
    let flat = run("tormach", &format!("{HEAD}{HOLE}{HOLE}{END}"), None);
    for call in ["M98 O100 L2", "M98 P100 L2", "M98 P100 Q2"] {
        let text = format!("{HEAD}{call}\n{END}o100 sub\n{HOLE}M99\n");
        let o = run("tormach", &text, None);
        assert!(o.report.pass, "{call}: {:?}", o.report.issues);
        assert_eq!(o.dexel.h, flat.dexel.h, "{call}");
    }
}

#[test]
fn a_pathpilot_m98_that_no_fact_covers_stays_an_error() {
    for (control, text, why) in [
        // M99 must end the subroutine of an M98.
        (
            "tormach",
            format!("{HEAD}M98 O100\n{END}o100 sub\n{HOLE}o100 endsub\n"),
            "do not mix",
        ),
        (
            "tormach",
            format!("o9 sub\no9 endsub\n{HEAD}o9 call\nM98 O100\n{END}o100 sub\nM99\n"),
            "do not mix",
        ),
        (
            "tormach",
            format!("{HEAD}M98 O100\n{END}o100 sub\nM98 O200\nM99\no200 sub\nM98 O100\nM99\n"),
            "calls itself",
        ),
        // The call must be above the subroutine.
        (
            "tormach",
            format!("{HEAD}M98 O200\n{END}o100 sub\nM99\no200 sub\nM98 O100\nM99\n"),
            "not below the call",
        ),
        (
            "tormach",
            format!("{HEAD}M98 O100\n{END}o100 sub\nM99\nO100\nM99\n"),
            "2 lines start",
        ),
        (
            "tormach",
            format!("{HEAD}M98 O100\n{END}o100 sub\nG0 Z6.\n"),
            "has no return",
        ),
        // LinuxCNC does not let M99 end a `sub` (p.991).
        (
            "linuxcnc",
            format!("{HEAD}M98 P100\n{END}o100 sub\nM99\n"),
            "do not mix",
        ),
    ] {
        let o = run(control, &text, None);
        assert!(
            fails_with(&o, why),
            "{control}: {why}: {:?}\n{text}",
            o.report.issues
        );
    }
}

#[test]
fn the_header_line_of_a_centroid_subprogram_is_read_too() {
    // T8 is called a drill and a tap: no angle is assumed for it (#54).
    let mut cfg = config("centroid");
    cfg.assumed.drill = Some(118.0);
    let main = "G21 G90\n(T8 drill - DRILL D6)\nT8 M6\nM3\nG0 X0 Y0 Z5\nG1 Z-1 F100\nG0 Z5\nM2\n";
    let text = format!("O9100 (tap T8)\nM99\n{main}");
    let o = gcode_sim::run(&text, "t.nc", None, &cfg).unwrap();
    assert!(!o.report.pass);
    assert!(rules(&o).iter().any(|r| r.0 == "tool-comments-disagree"));
    // An M99 there ends the subprogram: the main program after it is not skipped.
    let text = format!("O9100 M99\n{HEAD}G1 Z-3. F300\n{END}");
    let o = run("centroid", &text, None);
    assert!(o.report.pass, "{:?}", o.report.issues);
    assert!((h(&o.dexel, -9.95, 0.05) + 3.0).abs() < 1e-9);
}
