//! A refused SINUMERIK block changes no state (#5), and the arc messages and tolerances that the
//! review of d39f880 asked for. The programs are written by hand for these tests.

use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, Program, interpret};
use gcode_sim::issue::{Severity, Units};

fn read(control: &str, text: &str) -> Program {
    let o = Options {
        chord_mm: 0.002,
        ..Options::default()
    };
    interpret(text, &Dialect::by_name(control).unwrap(), &o)
}

fn errors(p: &Program) -> Vec<(&'static str, usize)> {
    let bad = p.issues.iter().filter(|i| i.severity == Severity::Error);
    bad.map(|i| (i.rule, i.line)).collect()
}

/// Refused by its words, by a call, by a code, or by its move: each kind leaves the modes alone.
#[test]
fn a_refused_block_changes_no_mode() {
    let head = "G17 G71 G90 G54\nT1 M6 D1\nS5000 M3\nG0 X9 Y9 Z9\n";
    for why in ["TRANS X1", "A5", "G74", "G59", "G3 X5 Y5", "X5 K1 G1"] {
        for code in ["G70", "G91", "G18", "G500", "G55", "D0", "M5"] {
            let p = read(
                "sinumerik",
                &format!("{head}{code} {why}\nG0 X1 Y1 Z1\nM30\n"),
            );
            let found = errors(&p);
            // The only other error can be of the refused block itself.
            assert!(!found.is_empty(), "{code} {why}");
            assert!(found.iter().all(|e| e.1 == 5), "{code} {why}: {found:?}");
            let last = p.moves.last().unwrap();
            assert_eq!((last.line, last.to), (6, [1.0; 3]), "{code} {why}");
            assert!(last.spindle_on, "{code} {why}");
            assert_eq!(p.units, Some(Units::Mm), "{code} {why}");
            assert!(!p.work_offsets.contains("G55"), "{code} {why}");
        }
    }
}

#[test]
fn a_refused_block_does_not_end_the_program() {
    for end in ["M30 TRANS X1", "M2 G74", "M17 A5", "M30 G3 X5 Y5"] {
        let p = read(
            "sinumerik",
            &format!("G17 G71\nT1 M6\nG0 X9 Y9 Z9\n{end}\nG0 X1 Y1 Z1\nTRANS X2\n"),
        );
        assert_eq!(p.moves.last().unwrap().line, 5, "{end}");
        assert!(errors(&p).contains(&("macro", 6)), "{end}");
    }
}

/// The motion code of a refused block is not in force, and neither is the one before it.
#[test]
fn no_motion_mode_is_in_force_after_a_refused_block() {
    for bad in ["G1 A5", "G3 X5 Y5", "X=IC(1) K1"] {
        let p = read(
            "sinumerik",
            &format!("G17 G71\nT1 M6\nG0 X9 Y9 Z9\n{bad}\nX1 Y1 Z1\n"),
        );
        assert!(errors(&p).contains(&("no-motion-mode", 5)), "{bad}");
        assert_eq!(p.moves.len(), 1, "{bad}");
    }
}

/// A tool that a refused block names is not loaded, and the one before it is not taken for it.
#[test]
fn the_tool_is_not_known_after_a_refused_tool_change() {
    for (change, tool) in [
        ("T2 M6 TRANS X1", None),
        ("T2 M6 X5", None),
        ("R1=5 T2 M6", None),
        ("R1=5 T2\nM6", None),
        ("T2 TRANS X1\nM6", None),
        ("T=\"DRILL\" M6", None),
        ("T=\"DRILL\"\nM6", None),
        ("TRANS X1", Some(1)),
    ] {
        let p = read(
            "sinumerik",
            &format!("G17 G71\nT1 M6\nG0 X9 Y9 Z9\n{change}\nG0 X1 Y1 Z1\n"),
        );
        assert_eq!(p.moves.last().unwrap().tool, tool, "{change}");
        assert!(!errors(&p).is_empty(), "{change}");
    }
}

/// The unit of a refused block is not the unit of the tool comments before it.
#[test]
fn a_refused_unit_does_not_scale_the_tool_comments() {
    let tail = "G71 G17\nT8 M6\nG0 X1 Y1 Z1\nM30\n";
    let comment = "; T8 rough - BULL-NOSE D6 R0.5\n";
    let good = read("sinumerik", &format!("{comment}{tail}"));
    assert!(good.comment_tools.contains_key(&8), "{:?}", good.issues);
    for why in ["TRANS X1", "G3 X5 Y5"] {
        let bad = read("sinumerik", &format!("{comment}G70 {why}\n{tail}"));
        assert_eq!(bad.comment_tools, good.comment_tools, "{why}");
    }
}

#[test]
fn the_default_options_simulate_an_arc() {
    for (control, unit) in [("linuxcnc", "G21"), ("sinumerik", "G71")] {
        let d = Dialect::by_name(control).unwrap();
        let text = format!("{unit} G17\nG0 X10 Y0 Z1\nG3 X0 Y10 I-10 F100\n");
        let p = interpret(&text, &d, &Options::default());
        assert_eq!(errors(&p), [], "{control}");
        assert_eq!(p.moves.last().unwrap().to, [0.0, 10.0, 1.0]);
        // Each chord is within the tolerance of the circle.
        for m in p.moves.iter().filter(|m| m.line == 3) {
            let mid = [0, 1].map(|i| (m.from[i].unwrap() + m.to[i]) / 2.0);
            assert!(10.0 - mid[0].hypot(mid[1]) <= 0.002 + 1e-9);
        }
    }
}

#[test]
fn a_chord_tolerance_that_is_not_above_zero_is_an_error() {
    let d = Dialect::by_name("linuxcnc").unwrap();
    for chord_mm in [0.0, -1.0, f64::NAN] {
        let o = Options {
            chord_mm,
            ..Options::default()
        };
        let p = interpret("G21 G17\nG0 X10 Y0 Z1\nG3 X0 Y10 I-10\n", &d, &o);
        assert_eq!((errors(&p), p.moves.len()), (vec![("arc", 3)], 1));
        assert!(p.issues.iter().any(|i| i.text.contains("above zero")));
    }
}

/// Each spelling of a tool change or a tool word that the refused text can hold (the review of
/// 058bf5d). A text that cannot change the tool keeps it.
#[test]
fn a_refused_text_that_may_change_the_tool_forgets_it() {
    for (change, tool) in [
        ("T=\"DRILL\" M=6", None),
        ("T=\"DRILL\" M = 06", None),
        ("R1=5 M=6", None),
        ("R1=5 M 6", None),
        ("R1=5 m006", None),
        ("R1=5 M1=6", None),
        ("R1=6 M=R1", None),
        ("R1=6 M=(R1)", None),
        ("R1=6 M=3+3", None),
        ("M=AC(6)", None),
        ("MSG(\"a M6", None),
        ("X=R1M6", None),
        ("X=R1T2\nM6", None),
        ("R1=2 T=R1\nM6", None),
        ("R1=2 T1=2\nM6", None),
        ("R1=5 M3", Some(1)),
        ("R1=5 M=3", Some(1)),
        ("R1=5 M60", Some(1)),
        ("MSG(\"T2 M6\"<<R1)", Some(1)),
        ("MIRROR X0", Some(1)),
        ("TRANS X1\nM6", Some(1)),
    ] {
        let p = read(
            "sinumerik",
            &format!("G17 G71\nT1 M6\n{change}\nG0 X0 Y0 Z1\n"),
        );
        assert_eq!(p.moves.last().unwrap().tool, tool, "{change}");
        assert!(!errors(&p).is_empty(), "{change}");
    }
}

/// A refused move with no unit in force assumes none: the tool comments wait for the program's unit.
#[test]
fn a_refused_move_does_not_settle_the_unit() {
    let comment = "; T8 rough - BULL-NOSE D6 R0.5\n";
    let tail = "G70 G17\nT8 M6\nG0 X0 Y0 Z1\n";
    let good = read("sinumerik", &format!("{comment}{tail}"));
    assert!(good.comment_tools.contains_key(&8), "{:?}", good.issues);
    for bad in ["G3 X5 Y5", "G1 X=IC(1)", "G2 X5 CR=3"] {
        let p = read("sinumerik", &format!("{comment}{bad}\n{tail}"));
        assert_eq!(p.comment_tools, good.comment_tools, "{bad}");
        assert_eq!(p.units, Some(Units::Inch), "{bad}");
        // No move ran before G70, so no unit was assumed.
        assert!(p.issues.iter().all(|i| i.rule != "units-unset"), "{bad}");
    }
    // A move that is run still takes the unit, for the comments before it too, and says so.
    for (default_units, unit) in [(None, Units::Mm), (Some(Units::Inch), Units::Inch)] {
        let o = Options {
            default_units,
            ..Options::default()
        };
        let d = Dialect::by_name("sinumerik").unwrap();
        let p = interpret(&format!("{comment}G17 G0 X1 Y1 Z1\n"), &d, &o);
        assert_eq!(p.units, Some(unit));
        assert_eq!(p.moves[0].to, [unit.scale(); 3]);
        assert!(p.comment_tools.contains_key(&8), "{:?}", p.issues);
        let said = p.issues.iter().filter(|i| i.rule == "units-unset");
        assert_eq!(said.count(), 1);
    }
}

/// An arc that leaves the range is refused whole: none of its chords is cut.
#[test]
fn an_arc_that_leaves_the_range_makes_no_move() {
    for (control, unit) in [("sinumerik", "G71"), ("linuxcnc", "G21")] {
        let p = read(
            control,
            &format!("G17 {unit}\nG0 X999999 Y0 Z0\nG3 I1\nG3 I1 Z-1\n"),
        );
        assert!(errors(&p).contains(&("arc", 3)), "{control}");
        assert!(p.moves.iter().all(|m| m.line == 2), "{control}");
        assert!(p.arcs.is_empty(), "{control}");
    }
}

/// No fact gives the limit of this control, so the message does not say that the control refuses.
#[test]
fn the_radius_message_says_whose_limit_it_is() {
    let text = |control: &str, unit: &str| {
        let p = read(
            control,
            &format!("G17 {unit}\nG0 X10 Y0 Z1\nG3 X0 Y11 I-10\n"),
        );
        let found = p.issues.into_iter().find(|i| i.rule == "arc-radius");
        found.unwrap().text
    };
    let ours = text("sinumerik", "G71");
    assert!(!ours.contains("control refuses"), "{ours}");
    assert!(
        ours.contains("LinuxCNC") && ours.contains("not known"),
        "{ours}"
    );
    let theirs = text("linuxcnc", "G21");
    assert!(
        theirs.contains("the control refuses the arc (linuxcnc)"),
        "{theirs}"
    );
}
