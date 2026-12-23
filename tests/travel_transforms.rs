//! The travel of the machine (#18) together with rotation, mirror, polar coordinates and scaling
//! (#11), subprograms (#9) and the Mazak cycles (#7). The programs and the travels are made up for
//! the tests.

mod common;

use common::config;
use gcode_sim::Outcome;
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;

/// The first line of a body is line 4.
const HEAD: &str = "G21 G90 G17 G54\nT1 M6\nS5000 M3\n";
const LIMITS: &str = "0,0,0,100,100,100";
const NONE: [usize; 0] = [];

fn run_text(control: &str, text: &str, offsets: &[&str]) -> Outcome {
    let offsets: Vec<String> = offsets.iter().map(|s| s.to_string()).collect();
    let with_z = offsets.iter().any(|o| o.matches(',').count() == 2);
    let lengths: &[String] = if with_z { &["T1=0".into()] } else { &[] };
    let mut cfg = config(control);
    cfg.travel = Travel::parse(Some(LIMITS), &offsets, lengths).unwrap();
    gcode_sim::run(text, "t.nc", None, &cfg).unwrap()
}

fn run(control: &str, body: &str, offsets: &[&str]) -> Outcome {
    run_text(control, &format!("{HEAD}{body}M30\n"), offsets)
}

fn without_travel(control: &str, body: &str) -> Outcome {
    let text = format!("{HEAD}{body}M30\n");
    gcode_sim::run(&text, "t.nc", None, &config(control)).unwrap()
}

/// The errors, as (rule, line).
fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    let errors = all.filter(|i| i.severity == Severity::Error);
    errors.map(|i| (i.rule, i.line)).collect()
}

/// The lines past a limit; no other error is expected.
fn past(o: &Outcome) -> Vec<usize> {
    let lines = errors(o).into_iter().map(|(rule, line)| {
        assert_eq!(rule, "travel", "{:?}", o.report.issues);
        line
    });
    lines.collect()
}

fn said(o: &Outcome, rule: &str) -> String {
    let mut texts = o.report.issues.iter().filter(|i| i.rule == rule);
    texts.next().map(|i| i.text.clone()).unwrap_or_default()
}

#[test]
fn the_place_that_a_transform_gives_is_checked() {
    // Zero is in the middle of X and Y: 50 mm each way. The first number is good, the second is not,
    // and the numbers as programmed would say the opposite, or name the other axis.
    for (control, start, good, bad, axis) in [
        (
            "fanuc",
            "G68 X0. Y0. R90.",
            "X49. Y0.",
            "X0. Y60.",
            "X goes to -10.000",
        ),
        (
            "haas",
            "G68 X0. Y0. R90.",
            "X49. Y0.",
            "X60. Y0.",
            "Y goes to 110.000",
        ),
        // About X20, X-15 is at 55 and X-9 at 49.
        (
            "fanuc",
            "G51.1 X20.",
            "X-9. Y0.",
            "X-15. Y0.",
            "X goes to 105.000",
        ),
        (
            "haas",
            "G51 X0. Y0. Z0. P2.",
            "X24. Y0.",
            "X30. Y0.",
            "X goes to 110.000",
        ),
        (
            "centroid",
            "G51 X0. Y0. I-2. J1.",
            "X24. Y0.",
            "X30. Y0.",
            "X goes to -10.000",
        ),
        // A radius of 70 at 45 degrees is X49.5 Y49.5; an angle of 60 is Y60.6.
        (
            "fanuc",
            "G16",
            "X70. Y45.",
            "X70. Y60.",
            "Y goes to 110.622",
        ),
    ] {
        let body = |xy: &str| format!("G0 X0. Y0. Z5.\n{start}\nG0 {xy}\n");
        let o = run(control, &body(good), &["G54=50,50"]);
        assert_eq!(past(&o), NONE, "{control} {start}");
        let o = run(control, &body(bad), &["G54=50,50"]);
        assert_eq!(past(&o), [6], "{control} {start}");
        assert!(said(&o, "travel").contains(axis), "{}", said(&o, "travel"));
    }
    // The widest part of a turned arc: the half circle over X0 Y30 goes to X-60 after the turn.
    let arc = "G0 X0. Y0. Z5.\nG68 X0. Y0. R90.\nG0 X30. Y30.\nG3 X-30. Y30. I-30. J0. F100\n";
    let o = run("fanuc", arc, &["G54=50,50"]);
    assert_eq!(past(&o), [7]);
    // The top is between two chord points, less than 0.002 mm away.
    let text = said(&o, "travel");
    assert!(
        ["X goes to -10.000", "X goes to -9.99"]
            .iter()
            .any(|t| text.contains(t)),
        "{text}"
    );
}

#[test]
fn a_level_of_a_scaled_cycle_is_checked_where_it_is() {
    // Z30 is at 60. G98 returns there, and 21 more is 42 mm.
    let body = |up: &str| {
        format!(
            "G0 X0. Y0. Z5.\nG51 X0. Y0. Z0. P2.\nG0 X0. Y0. Z30.\nG98 G81 X1. Y0. Z1. R2. F100\nG80\nG91 G0 Z{up}\n"
        )
    };
    assert_eq!(past(&run("haas", &body("21."), &["G54=0,0,0"])), [9]);
    assert_eq!(past(&run("haas", &body("19."), &["G54=0,0,0"])), NONE);
}

#[test]
fn polar_coordinates_put_both_axes_in_the_work_offset_in_force() {
    let offsets = ["G54=0,0", "G55=60,0"];
    // The block names the angle only; its radius of 50 is then from the zero of G55.
    for next in ["G0 Y1.", "G81 Y1. Z1. R2. F100"] {
        let body = |offset: &str| {
            format!("G0 X0. Y0. Z5.\nG16\nG0 X50. Y0.\n{offset}\n{next}\nG80\nG15\n")
        };
        assert_eq!(past(&run("fanuc", &body("G54"), &offsets)), NONE, "{next}");
        assert_eq!(past(&run("fanuc", &body("G55"), &offsets)), [8], "{next}");
    }
}

#[test]
fn a_centre_from_a_position_of_another_work_offset_is_refused() {
    let offsets = ["G54=0,50", "G55=40,50"];
    for (control, start) in [("fanuc", "G68 R90."), ("haas", "G51 P2.")] {
        let body = |xy: &str| format!("G0 X20. Y0. Z5.\nG55\n{xy}\n{start}\nG0 X20. Y0.\n");
        let o = run(control, &body("G0 Z6."), &offsets);
        assert_eq!(errors(&o)[0], ("not-simulated", 7), "{control}");
        assert!(said(&o, "not-simulated").contains("another work offset"));
        // Written again in G55, it is known. Without a travel all work offsets are one zero.
        let o = run(control, &body("G0 X20. Y0. Z6."), &offsets);
        assert_eq!(errors(&o), [], "{control}");
        assert_eq!(errors(&without_travel(control, &body("G0 Z6."))), []);
    }
    // An X of G55 and a Y of G54 cannot be turned together: the first move needs both.
    let body = "G0 X0. Y0. Z5.\nG55\nG0 X5.\nG68 X0. Y0. R90.\nG0 X10.\n";
    assert_eq!(errors(&run("fanuc", body, &offsets)), [("position", 8)]);
}

#[test]
fn an_axis_that_a_rotation_leaves_in_place_is_not_reported_again() {
    for angle in 1..90 {
        let body = format!("G0 X110.3 Y20.7 Z5.\nG68 X1.1 Y2.3 R{angle}.\nG0 Z6.\nG0 Z7.\n");
        assert_eq!(past(&run("fanuc", &body, &["G54=0,0"])), [4], "{angle}");
    }
}

#[test]
fn the_chords_of_a_scaled_arc_are_counted_at_its_size() {
    let body = |start: &str| {
        format!("G0 X100. Y0. Z5.\n{start}G0 X100. Y0. Z5.\nG2 X100. Y0. I-100. J0. F100\n")
    };
    let at = |start: &str| {
        let mut cfg = config("haas");
        cfg.chord = 1e-7;
        let text = format!("{HEAD}{}M30\n", body(start));
        gcode_sim::run(&text, "t.nc", None, &cfg).unwrap()
    };
    // A radius of 100 needs about 70,000 chords, and one of 300 about 122,000.
    assert_eq!(errors(&at("")), []);
    let o = at("G51 X0. Y0. Z0. P3.\n");
    assert_eq!(errors(&o), [("arc", 7)]);
    assert!(said(&o, "arc").contains("more than 100000 chords"));
}

#[test]
fn a_p_that_can_be_of_a_work_offset_or_of_a_scaling_is_refused() {
    let offsets = ["G54=0,0", "G54 P2=90,0", "G54.1 P2=90,0"];
    for (code, name) in [
        ("G54 G51 X0. Y0. Z0. P2.", "G54"),
        ("G54.1 G51 X0. Y0. Z0. P2.", "G54.1 P2"),
        ("G54 G8 P2", "G54"),
    ] {
        let body = format!("G0 X0. Y0. Z5.\n{code}\nG0 X20. Y0. Z5.\n");
        let o = run("fanuc", &body, &offsets);
        assert!(
            errors(&o).contains(&("travel-work-offset", 5)),
            "{code}: {:?}",
            o.report.issues
        );
        assert!(o.report.work_offsets.contains(&name.to_string()), "{code}");
        let o = without_travel("fanuc", &body);
        assert_eq!(said(&o, "travel-work-offset"), "", "{code}");
    }
}

#[test]
fn a_subprogram_runs_in_the_work_offset_of_its_call() {
    let text = |second: &str| {
        format!(
            "O1\n{HEAD}G0 X0. Y0. Z5.\nM98 P9\n{second}\nM98 P9\nM30\nO9\nG0 X50. Y0.\nG91 G0 X5.\nG90\nM99\n"
        )
    };
    let offsets = ["G54=0,0", "G55=47,0"];
    // X50 is at 97 in G55, and 5 more is past the limit.
    let o = run_text("fanuc", &text("G55"), &offsets);
    assert_eq!(past(&o), [12]);
    assert_eq!(past(&run_text("fanuc", &text("G54"), &offsets)), NONE);
}

#[test]
fn a_mazak_cycle_with_l0_keeps_its_start_level_in_its_work_offset() {
    // The first cycle starts at Z10 in G54, the second at Z10 in G55, where L0 stores its data.
    let body = |up: &str| {
        format!(
            "G0 X0. Y0. Z10.\nG98 G81 X0. Y0. Z1. R2. F100.\nG80\nG55\nG0 X0. Y0. Z10.\nG81 Z1. R2. L0\nX1.\nG80\nG91 G0 Z{up}\n"
        )
    };
    let on = |up: &str| run("mazak", &body(up), &["G54=0,0,0", "G55=0,0,80"]);
    assert_eq!(past(&on("15.")), [12]);
    assert_eq!(past(&on("9.")), NONE);
}
