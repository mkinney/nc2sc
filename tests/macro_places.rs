//! What was left of the macro variables (#160): a call that may be skipped and sets a variable, the
//! two names of a Haas variable, a setting beside an O number or after a comment, and an S below 0.
//! Our own short programs.

mod common;

use common::{rules, run};
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0. Y0. Z5.\n";
const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "haas", "centroid"];
const M98: [&str; 4] = ["linuxcnc", "tormach", "fanuc", "haas"];

/// A main program with `body` from line 6 on, and what stands below its M30.
fn program(body: &str, below: &str) -> String {
    format!("O1\n{HEAD}{body}G0 Z5.\nM30\n{below}")
}

fn at(o: &Outcome, rule: &str) -> Vec<(usize, Severity)> {
    let found = o.report.issues.iter().filter(|i| i.rule == rule);
    found.map(|i| (i.line, i.severity)).collect()
}

fn lowest(o: &Outcome) -> f64 {
    let z = o.program.moves.iter().map(|m| m.to[2]);
    z.fold(f64::INFINITY, f64::min)
}

/// The run fails with a `macro` error on that line, and its text has `why`.
fn refused(control: &str, text: &str, line: usize, why: &str) {
    let o = run(control, text, None);
    let mut found = o.report.issues.iter();
    let there = found.any(|i| i.rule == "macro" && i.line == line && i.text.contains(why));
    let issues = &o.report.issues;
    assert!(there && !o.report.pass, "{control}: {issues:?}\n{text}");
}

fn passes(control: &str, text: &str) -> Outcome {
    let o = run(control, text, None);
    assert!(o.report.pass, "{control}: {:?}\n{text}", o.report.issues);
    o
}

const SKIPS: &str = "a call that starts with /";

#[test]
fn a_variable_that_a_skipped_call_sets_is_not_known_after_it() {
    let cut = "G1 Z#100 F100\n";
    for control in M98 {
        let go = |body: &str, sub: &str, line: usize| {
            refused(control, &program(body, sub), line, SKIPS);
        };
        let sets = "O50\n#100=-5.\nM99\n";
        go(&format!("#100=-1.\n/M98 P50\n{cut}"), sets, 8);
        // With no value before the call.
        go(&format!("/M98 P50\n{cut}"), sets, 7);
        // Through another variable.
        go("#100=-1.\n/M98 P50\n#101=#100\nG1 Z#101 F100\n", sets, 8);
        // The / is in a subprogram.
        let inner = format!("O50\n/M98 P60\nM99\n{}", sets.replace("O50", "O60"));
        go(&format!("#100=-1.\nM98 P50\n{cut}"), &inner, 8);
        // Each run of the call sees the value of the run before.
        let down = "O50\n#100=[#100-1.]\nG1 Z#100 F100\nM99\n";
        let body = "#100=0.\n/M98 P50 L3\nG1 Z[#100-1.] F100\n";
        go(body, down, 8);
        assert_eq!(lowest(&run(control, &program(body, down), None)), -3.0);
    }
    let text = program(
        &format!("#100=-1.\n/M97 P50\n{cut}"),
        "N50 #101=1.\n#100=-5.\nM99\n",
    );
    refused("haas", &text, 8, SKIPS);
    let text = format!("O9150\n#100=-5.\nM99\n{HEAD}/M98 P9150\n{cut}M30\n");
    refused("centroid", &text, 9, SKIPS);
    for control in ["linuxcnc", "tormach"] {
        let text = format!("o9 sub\n#100=-5.\no9 endsub\n{HEAD}#100=-1.\n/o9 call\n{cut}M2\n");
        refused(control, &text, 10, SKIPS);
    }
}

#[test]
fn a_skipped_call_that_changes_no_variable_that_is_used_passes() {
    let cut = "G1 Z#100 F100\n";
    let uses = "O50\n#101=-2.\nG1 Z#101 F100\nG0 Z5.\nM99\n";
    for control in M98 {
        for (body, sub) in [
            ("#100=-1.\n/M98 P50\n", uses),
            // Set again after the call.
            ("/M98 P50\n#100=-1.\n", &uses.replace("#101", "#100")),
            // The call gives the old value back.
            (
                "#100=-1.\n/M98 P50\n",
                "O50\n#100=[#100-1.]\n#100=[#100+1.]\nM99\n",
            ),
        ] {
            let o = passes(control, &program(&format!("{body}{cut}"), sub));
            assert_eq!(at(&o, "block-skip").len(), 1, "{control}");
        }
        // Without the slash.
        let text = program(&format!("M98 P50\n{cut}"), "O50\n#100=-2.\nM99\n");
        assert_eq!(lowest(&passes(control, &text)), -2.0);
    }
    // The caller has its own #1 again.
    for control in ["linuxcnc", "tormach"] {
        let sub = "o9 sub\n#1=[#1-1.]\nG1 Z#1 F100\nG0 Z5.\no9 endsub\n";
        let text = format!("{sub}{HEAD}#1=-1.\n/o9 call [-2.]\nG1 Z#1 F100\nM2\n");
        assert_eq!(lowest(&passes(control, &text)), -3.0);
    }
}

/// 96-8210 p.308 and p.309: #10100 is #100. p.314: #10000 to #10999 are for free use.
#[test]
fn a_haas_variable_with_two_names_has_one_value() {
    let x = |body: &str| {
        let o = passes("haas", &format!("{HEAD}{body}G0 Z5.\nM30\n"));
        o.program.moves.iter().map(|m| m.to[0]).next_back()
    };
    for (set, get) in [
        ("#10100", "#10100"),
        ("#800", "#800"),
        ("#100", "#10100"),
        ("#10999", "#999"),
        ("#549", "#10549"),
        ("#10600", "#600"),
        ("#10000", "#10000"),
        ("#10499", "#10499"),
        ("#10700", "#10700"),
        ("#[10100+1]", "#101"),
    ] {
        let body = format!("{set}=8.\nG1 X{get} F100\n");
        assert_eq!(x(&body), Some(8.0), "{body}");
    }
    let refused = |body: &str, line, why| {
        refused("haas", &format!("{HEAD}{body}M30\n"), line, why);
    };
    // No name of the two keeps an old value.
    for unread in ["POW[1]", "SQRT[0-1]"] {
        let body = format!("#100=8.\n#10100={unread}\nG1 X#100 F100\n");
        refused(&body, 7, "no value");
    }
    assert_eq!(x("#100=8.\n#10100=ABS[1]\nG1 X#100 F100\n"), Some(1.0));
    // #10050 and #10700 have no older name, and #700 is the control's own (p.309).
    refused("#10050=5.\nG1 X#50 F100\n", 6, "for free use");
    refused("#10001=5.\nG1 X#1 F100\n", 6, "no value");
    for n in [700, 799, 10_550, 10_599, 11_000] {
        refused(&format!("#{n}=1.\n"), 5, "for free use");
    }
    // The probe option takes #10147 to #10199 too.
    let o = passes("haas", &format!("{HEAD}#10150=5.\nG1 X#150 F100\nM30\n"));
    assert_eq!(at(&o, "macro-option"), [(5, Severity::Warning)]);
    // The other controls have no such numbers.
    for control in ["fanuc", "centroid", "linuxcnc", "tormach"] {
        let o = run(control, &format!("{HEAD}#10100=8.\nM30\n"), None);
        assert!(rules(&o).contains(&("macro", 5)), "{control}");
    }
}

#[test]
fn a_setting_beside_an_o_number_is_run_with_a_warning() {
    let sub = "O50 #1=-2.\nG1 Z#1 F100\nM99\n";
    for control in ["fanuc", "haas"] {
        for sub in [sub, &sub.replace("O50", "O0050 (SLOT)")] {
            let o = passes(control, &program("M98 P50\n", sub));
            assert_eq!(lowest(&o), -2.0, "{control}");
            assert!(at(&o, "macro-place").contains(&(9, Severity::Warning)));
            assert!(at(&o, "after-end").is_empty(), "{control}");
        }
        // The other rules of an O number hold too.
        let twice = run(control, &program("M98 P50\n", &sub.repeat(2)), None);
        assert!(rules(&twice).contains(&("subprogram", 6)), "{control}");
        let on = run(control, &format!("O1\n{HEAD}{sub}"), None);
        assert!(rules(&on).contains(&("subprogram", 6)), "{control}");
        let text = program("M98 P50\n", &format!("/{sub}"));
        refused(control, &text, 9, "may be skipped");
        let text = program("#1=-2.\nM98 P50\n", "O50 G1 Z#1 F100\nM99\n");
        refused(control, &text, 10, "O number");
        let o = passes(control, &program("G1 X5. F100\n", sub));
        assert_eq!(at(&o, "after-end"), [(9, Severity::Warning)], "{control}");
    }
    let text = format!("O9150 #1=-2.\nG1 Z#1 F100\nM99\n{HEAD}M98 P9150\nM30\n");
    assert_eq!(lowest(&passes("centroid", &text)), -2.0);
    // Nothing else is on the line of an O number there (LinuxCNC p.989).
    for control in ["linuxcnc", "tormach"] {
        let text = program("M98 P50\n", sub);
        refused(control, &text, 9, "O number");
        let o = run(control, &text, None);
        assert!(!rules(&o).contains(&("subprogram", 6)), "{control}");
    }
}

#[test]
fn a_comment_before_a_setting_is_read() {
    for control in FIVE {
        for line in ["(depth) #100=-2.", "N5 (a) (b) #100=-2. (c)"] {
            let o = passes(
                control,
                &format!("{HEAD}{line}\nG1 Z#100 F100\nG0 Z5.\nM30\n"),
            );
            assert_eq!(lowest(&o), -2.0, "{control}: {line}");
            let warned = at(&o, "macro-place");
            if matches!(control, "fanuc" | "centroid") {
                assert_eq!(warned, [(5, Severity::Warning)], "{control}");
            } else {
                assert!(warned.is_empty(), "{control}");
            }
        }
        let text = format!("{HEAD}#1=-1.\n(a) /#1=-2.\nG1 Z#1 F100\nM30\n");
        refused(control, &text, 6, "may be skipped");
        refused(control, &text, 7, "no value");
    }
}

#[test]
fn a_written_s_below_zero_is_reported_with_no_cut_too() {
    let go = |control: &str, s: &str| {
        let text = format!("{HEAD}G1 X5. F100.\n{s}\nG0 Z5.\nM30\n");
        run(control, &text, None)
    };
    for (control, severity) in [
        ("linuxcnc", Severity::Error),
        ("tormach", Severity::Error),
        ("haas", Severity::Error),
        ("fanuc", Severity::Warning),
        ("centroid", Severity::Warning),
        ("grblhal", Severity::Warning),
        ("mach3", Severity::Warning),
        ("mach4", Severity::Warning),
        ("mazak", Severity::Warning),
        ("okuma", Severity::Warning),
        ("sinumerik", Severity::Warning),
    ] {
        let o = go(control, "S-100");
        assert_eq!(at(&o, "speed-below-zero"), [(6, severity)], "{control}");
        for right in ["S0", "S100", "M4 S200"] {
            let o = go(control, right);
            assert!(at(&o, "speed-below-zero").is_empty(), "{control} {right}");
        }
    }
    // Grbl refuses the block.
    assert!(rules(&go("grbl", "S-100")).contains(&("block-refused", 6)));
}
