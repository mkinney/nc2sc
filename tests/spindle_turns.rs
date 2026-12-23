//! A cut while the spindle does not turn: M0 and M1 (#105), S0 or no S (#106), a tool change (#107).
//! Provenance: our own hand-written programs, those of the issues among them; the rules are ncfacts
//! claims (pages in `src/spindle.rs`).

mod common;

use common::run;
use gcode_sim::Outcome;
use gcode_sim::dialect::NAMES;

const OFF: &str = "cut-spindle-off";
const UNSURE: &str = "spindle-unsure";

/// The findings about the spindle: rule and line.
fn spindle(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter().map(|i| (i.rule, i.line));
    all.filter(|(rule, _)| [OFF, UNSURE].contains(rule))
        .collect()
}

/// A program in the words of the control: two tool changes, `spindle` as line 5, then two cuts in
/// metal on lines 8 and 9 with `between` as line 7. T1 and T5 are flat end mills.
fn program(control: &str, spindle: &str, between: &str) -> String {
    let (unit, offset, length) = match control {
        "okuma" => ("G21", "G15 H1", "G56 H1"),
        "sinumerik" => ("G71", "G54", "D1"),
        _ => ("G21", "G54", "G94"),
    };
    format!(
        "{unit} G90 G17 G94\n{offset}\nT1 M6\n{length}\n{spindle}\nG0 X-30. Y0. Z-1.\n{between}\nG1 X0. F300.\nG1 X30.\nG0 Z5.\nM30\n"
    )
}

/// `spindle` on line 5 and `between` on line 7 give these findings.
fn check(control: &str, start: &str, between: &str, want: &[(&'static str, usize)]) {
    let o = run(control, &program(control, start, between), None);
    let found = spindle(&o);
    assert_eq!(
        found, want,
        "{control}: {start} / {between}: {:?}",
        o.report.issues
    );
    let error = want.iter().any(|(rule, _)| *rule == OFF);
    assert!(!(error && o.report.pass), "{control}");
}

const TWO_ERRORS: &[(&str, usize)] = &[(OFF, 8), (OFF, 9)];
/// One warning for each cause, on the first cut after it.
const ONE_WARNING: &[(&str, usize)] = &[(UNSURE, 8)];

/// Every control but Grbl, which has no tool change.
fn controls() -> impl Iterator<Item = &'static str> {
    NAMES.split(", ").map(str::trim).filter(|c| *c != "grbl")
}

#[test]
fn an_ordinary_program_has_no_finding() {
    for c in controls() {
        for start in ["S5000 M3", "M3 S5000", "M4 S5000"] {
            check(c, start, "", &[]);
        }
        // The speed may come after M3, and M3 again after a stop.
        check(c, "M3", "S5000", &[]);
        check(c, "S5000 M3", "M1\nM3", &[]);
        check(c, "S5000 M3", "M0\nM4", &[]);
    }
}

#[test]
fn a_cut_after_a_program_stop() {
    for c in controls() {
        let want = match c {
            "haas" | "mach4" | "okuma" => TWO_ERRORS,
            "grblhal" => &[], // the spindle stays on (p.16)
            _ => ONE_WARNING,
        };
        for stop in ["M0", "M1", "M00", "M01"] {
            check(c, "S5000 M3", stop, want);
        }
    }
}

#[test]
fn a_program_stop_comes_after_the_move_of_its_block() {
    for c in ["linuxcnc", "haas", "fanuc", "mach4", "sinumerik"] {
        let p = program(c, "S5000 M3", "").replace("G1 X30.", "G1 X30. M0");
        assert_eq!(spindle(&run(c, &p, None)), [], "{c}");
        // Also after an M3 of its block.
        let p = program(c, "S5000 M3 M0", "");
        assert!(!spindle(&run(c, &p, None)).is_empty(), "{c}");
    }
}

#[test]
fn a_cut_with_s0_is_an_error() {
    for c in controls() {
        check(c, "S0 M3", "", TWO_ERRORS);
        check(c, "S5000 M3", "S0", TWO_ERRORS);
    }
}

#[test]
fn a_cut_with_no_s_at_all() {
    for c in controls() {
        let want = match c {
            "haas" => TWO_ERRORS, // M3 needs a speed (workbook p.25)
            _ => ONE_WARNING,
        };
        check(c, "M3", "", want);
    }
}

#[test]
fn on_grbl_the_speed_is_0_until_an_s() {
    let p = |s: &str| {
        format!("G21 G90 G17 G94\nT1\n{s}\nG0 X-30 Y0 Z5\nG0 Z-1\nG1 X30 F300\nG0 Z5\nM30\n")
    };
    for s in ["M3", "M3 S0"] {
        assert_eq!(spindle(&run("grbl", &p(s), None)), [(OFF, 6)], "{s}");
    }
    assert_eq!(spindle(&run("grbl", &p("M3 S900"), None)), []);
    // No fact says what M0 does to the spindle.
    assert_eq!(
        spindle(&run("grbl", &p("M3 S900\nM0"), None)),
        [(UNSURE, 7)]
    );
}

#[test]
fn g97_does_not_take_the_speed_away() {
    for c in ["linuxcnc", "haas", "fanuc", "mach4"] {
        check(c, "S5000 M3", "G97", &[]);
    }
}

#[test]
fn a_cut_after_a_tool_change() {
    for c in controls() {
        let want = match c {
            "linuxcnc" | "tormach" | "haas" => TWO_ERRORS,
            _ => ONE_WARNING,
        };
        // The second tool change, and the levels that it needs again.
        let again = match c {
            "okuma" => "T5 M6\nG56 H5\nG0 Z-1.",
            _ => "T5 M6\nG0 Z-1.",
        };
        let more = again.lines().count() - 1;
        let want: Vec<_> = want.iter().map(|(r, l)| (*r, l + more)).collect();
        check(c, "S5000 M3", again, &want);
        check(c, "S5000 M3", &format!("{again}\nM3"), &[]);
        check(c, "S5000 M3", &format!("{again}\nM3 S900"), &[]);
    }
}

#[test]
fn m3_in_the_block_of_the_tool_change_comes_after_it() {
    for c in ["linuxcnc", "tormach", "haas", "fanuc", "centroid", "mach3"] {
        check(c, "S5000 M3", "M3 T5 M6\nG0 Z-1.", &[]);
    }
}

#[test]
fn a_haas_cycle_can_start_the_spindle_itself() {
    let p = |stop: &str, cycle: &str| {
        format!(
            "G21 G90 G17 G94\nT4 M6\nS900 M3\nG0 X0. Y0. Z5.\n{stop}\n{cycle} Z-3. R2. F90.\nG80\nM30\n"
        )
    };
    // G81 takes the last M3, M4 or M5 and else M3 (p.409): open after a stop, so no error.
    for cycle in ["G81", "G82", "G83 Q1."] {
        assert_eq!(
            spindle(&run("haas", &p("M0", cycle), None)),
            [(UNSURE, 6)],
            "{cycle}"
        );
    }
    // G84 starts the spindle (workbook p.88).
    assert_eq!(spindle(&run("haas", &p("M0", "G84"), None)), []);
    // M5 stays an error, and other controls have no such fact.
    assert_eq!(spindle(&run("haas", &p("M5", "G81"), None)), [(OFF, 6)]);
    assert_eq!(spindle(&run("mach4", &p("M0", "G81"), None)), [(OFF, 6)]);
}

#[test]
fn fanuc_clears_s_when_rigid_tapping_ends() {
    let p = |end: &str, cut: &str| {
        format!(
            "G21 G90 G17 G94\nT1 M6\nS900 M3\nG0 X10. Y10. Z5.\nM29 S500\nG84 Z-1. R2. F500.\n{end}\n{cut}\nG1 X12. Z-2. F90.\nG0 Z5.\nM30\n"
        )
    };
    for end in ["G80", "G0 Z5."] {
        let o = run("fanuc", &p(end, "M3"), None);
        assert_eq!(spindle(&o), [(OFF, 9)], "{end}: {:?}", o.report.issues);
        assert_eq!(
            spindle(&run("fanuc", &p(end, "S900 M3"), None)),
            [],
            "{end}"
        );
    }
    // Without M29 it is no rigid tapping.
    let floating = p("G80", "M3").replace("M29 S500", "S500");
    assert_eq!(spindle(&run("fanuc", &floating, None)), []);
    // M29 turns the spindle for its cycle, also after a tool change or a stop.
    let stopped = p("G80", "S900 M3").replace("M29 S500", "M0\nM29 S500");
    assert_eq!(spindle(&run("fanuc", &stopped, None)), []);
}

#[test]
fn m5_or_m6_does_not_hide_the_end_of_rigid_tapping() {
    let p = |stop: &str, end: &str, start: &str| {
        format!(
            "G21 G90 G17 G94\nT1 M6\nG0 X10. Y10. Z5.\nM29 S500\nG84 Z-1. R2. F500.\n{stop}\n{end}\n{start}\nG1 X12. Z-2. F90.\nG0 Z5.\nM30\n"
        )
    };
    for (stop, end) in [
        ("M5", "G80"),
        ("M5", "G0 Z5."),
        ("T5 M6", "G80"),
        ("T5 M6", "G0 Z5."),
        ("M5\nT5 M6", "G80"),
    ] {
        let line = 8 + stop.lines().count();
        let o = run("fanuc", &p(stop, end, "M3"), None);
        assert_eq!(spindle(&o), [(OFF, line)], "{stop} / {end}");
        let o = run("fanuc", &p(stop, end, "S900 M3"), None);
        assert_eq!(spindle(&o), [], "{stop} / {end}");
    }
}

#[test]
fn g0_ends_rigid_tapping_as_g80_does() {
    // The second G84 has no M29, so its end leaves the S alone.
    for end in ["G80", "G0 Z5."] {
        let p = format!(
            "G21 G90 G17 G94\nT1 M6\nG0 X10. Y10. Z5.\nM29 S500\nG84 Z-1. R2. F500.\n{end}\nS900 M3\nG84 X20. Z-1. R2. F900.\nG80\nG1 X22. Z-2. F90.\nG0 Z5.\nM30\n"
        );
        assert_eq!(spindle(&run("fanuc", &p, None)), [], "{end}");
    }
    // An M29 before the G0 to the first hole stays in force.
    let p = "G21 G90 G17 G94\nT1 M6\nM29 S500\nG0 X10. Y10. Z5.\nG84 Z-1. R2. F500.\nG80\nM30\n";
    assert_eq!(spindle(&run("fanuc", p, None)), []);
}

#[test]
fn a_compensated_cut_keeps_the_state_of_its_own_block() {
    let p = |before: &str, after: &str| {
        format!(
            "G21 G90 G17 G94\nT1 M6\nS900 M3\nG0 X-30 Y0 Z-1\nG41 D1 G1 X-25 F300\n{before}\nG1 X30\n{after}\nG40 G1 Y-30\nM30\n"
        )
    };
    // The cut of line 7 is run when line 9 is read.
    for (stop, rule) in [("S0", OFF), ("M0", UNSURE)] {
        let o = run("linuxcnc", &p(stop, "S900 M3"), None);
        assert_eq!(spindle(&o), [(rule, 7)], "{:?}", o.report.issues);
        assert!(o.report.run.cutting_moves > 0);
        assert_eq!(spindle(&run("linuxcnc", &p("", stop), None)), []);
    }
}

#[test]
fn a_thread_has_the_same_checks() {
    let table = "1 flat 5\n2 tap 6 pitch=1\n";
    let mut c = common::config("mach4");
    c.tools = gcode_sim::tools::parse_table(table).unwrap();
    let p = |stop: &str| {
        format!(
            "G21 G90 G17 G94 G98\nT1 M6\nS900 M3\nG0 X0 Y0 Z5\nG1 Z-9 F100\nG0 Z5\nT2 M6\nS500 M3\nG0 Z5\n{stop}\nG84 X0 Y0 Z-6 R2 F500\nG80\nM30\n"
        )
    };
    let run = |control: &str, stop: &str| {
        c.control = control.into();
        spindle(&gcode_sim::run(&p(stop), "t.nc", None, &c).unwrap())
    };
    let mut run = run;
    assert_eq!(run("mach4", ""), []);
    assert_eq!(run("mach4", "M0"), [(OFF, 11)]);
    assert_eq!(run("centroid", "M0"), [(UNSURE, 11)]);
}
