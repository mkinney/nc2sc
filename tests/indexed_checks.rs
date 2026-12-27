//! An indexed A axis (#13): what is an error (a turn with the tool low, a part of the tool in the
//! chuck, the tailstock or the bar, a tip that comes out below), and which A words are read. The
//! programs are written by hand here, and the amounts are worked out by hand beside them.

mod common;

use common::bar::{START, found, go, round, setup, text};
use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::rotary::{Bar, Indexed, Setup, run_indexed};

const BAR: Bar = Bar::Round(28.0);

fn haas(body: &str) -> Indexed {
    go("haas", &format!("{START}{body}M30\n"), &setup(BAR), None)
}

/// The line of the first block of a body.
const FIRST: usize = 6;

#[test]
fn a_turn_with_the_tool_low_is_an_error() {
    // The bar's radius is 14; the tool is over it at Z10.
    let low = "G0 X-20. Y-20.\nG0 Z10.\nG0 Y-10.\nG0 A90.\nG0 Z30.\n";
    let o = haas(low);
    assert!(
        found(&o).contains(&("a-turns-low", FIRST + 3)),
        "{:?}",
        found(&o)
    );
    // At Y-10 the tool reaches to Y-7, and its tip is 10 up: 14 - sqrt(49 + 100) = 1.793.
    let said = text(&o, "a-turns-low");
    assert!(
        said.contains("the cutter is 1.793 mm inside the circle that the bar sweeps"),
        "{said}"
    );
    assert!(
        said.contains("from A0 to A90") && said.contains("Z14.000"),
        "{said}"
    );
    let bar = o.report.bar.as_ref().unwrap();
    assert!((bar.least_turn_room_mm.unwrap() + 1.793).abs() < 1e-3);
    assert_eq!(bar.least_turn_room_line, Some(FIRST + 3));
    // Over the top it is clear, also when the block of the turn goes on to another place.
    for clear in [
        "G0 X-20. Y0. Z14.\nG0 A90.\n",
        "G0 X-20. Y0. Z15.\nG0 A90. X-30.\n",
    ] {
        assert_eq!(found(&haas(clear)), [], "{clear}");
    }
    // Past the end of the bar it is clear at any height.
    assert_eq!(found(&haas("G0 X10. Y0.\nG0 Z-5.\nG0 A90.\nG0 Z30.\n")), []);
}

#[test]
fn a_turn_in_the_block_that_goes_down_or_up_is_an_error() {
    for body in [
        "G0 X-20. Y0.\nG0 A90. Z5.\n",
        "G0 X-20. Y-30.\nG0 Z5.\nG0 A90. Y0. Z30.\n",
    ] {
        let rules: Vec<_> = found(&haas(body)).iter().map(|f| f.0).collect();
        assert!(rules.contains(&"a-turns-low"), "{body} {rules:?}");
    }
}

#[test]
fn a_turn_counts_the_chuck_the_holder_and_the_nose() {
    // Over the chuck (radius 30, from X-50): 5 mm inside at Z25.
    let o = haas("G0 X-52. Y0.\nG0 Z31.\nG0 A90.\nG0 Z40.\n");
    assert_eq!(found(&o), []);
    let o = haas("G0 X-49. Y0. Z25.\nG0 A90.\nG0 Z40.\n");
    assert!(
        text(&o, "a-turns-low").contains("the cutter is 5.000 mm inside the circle that the chuck")
    );
    // The bar's side, 20 mm from the middle, with the holder (radius 15) low beside it: 9 mm inside.
    let o = haas("G0 X-10. Y-30.\nG0 Z-45.\nG0 Y-20.\nG0 A90.\nG0 Y-60.\nG0 Z40.\n");
    assert!(
        text(&o, "a-turns-low").contains("the holder is 9.000 mm inside the circle that the bar")
    );
    // The nose (radius 25) is above the holder, 80 mm over the tip: 14 mm - (35 - 25) = 4 mm.
    let o = haas("G0 X-10. Y-35.\nG0 Z-85.\nG0 A90.\nG0 Z40.\n");
    assert!(text(&o, "a-turns-low").contains("the spindle nose is 4.000 mm inside"));
}

#[test]
fn a_whole_turn_with_the_tool_low_is_an_error() {
    // The square's top is at Z10, and its corners sweep a radius of 10 * sqrt(2) = 14.142: a tool at
    // Z12 is 2.142 mm inside, also when the bar ends as it was.
    let bar = setup(Bar::Square(20.0));
    let run = |control: &str, body: &str| {
        let program = format!("{START}G0 X-20. Y0.\n{body}G90\nG0 Z30.\nM30\n");
        go(control, &program, &bar, None)
    };
    for control in [
        "haas", "linuxcnc", "tormach", "fanuc", "centroid", "grblhal", "mach3", "mach4",
    ] {
        for (body, line) in [
            ("G0 Z12.\nG90 G0 A360.\n", FIRST + 2),
            ("G0 Z12.\nG91 G0 A360.\n", FIRST + 2),
            ("G0 Z12.\nG91 G0 A720.\n", FIRST + 2),
            ("G0 Z12.\nG91 G0 A-360.\n", FIRST + 2),
            ("G0 A90.\nG0 Z12.\nG0 A450.\n", FIRST + 3),
            ("G0 A270.\nG0 Z12.\nG91 G0 A-360.\n", FIRST + 3),
        ] {
            let o = run(control, body);
            assert_eq!(found(&o), [("a-turns-low", line)], "{control} {body}");
            assert!(!o.report.pass, "{control} {body}");
            let said = text(&o, "a-turns-low");
            assert!(said.contains("2.142 mm inside"), "{said}");
        }
        // A that does not move sweeps nothing, and a whole turn over the circle is clear.
        for body in [
            "G0 Z12.\nG0 A0.\n",
            "G0 Z12.\nG91 G0 A0.\n",
            "G91 G0 A0.1\nG0 A0.2\nG90 G0 Z12.\nG0 A0.3\n",
            "G0 A360.\nG0 Z12.\nG0 A360.\n",
            "G0 Z15.\nG0 A360.\nG91 G0 A-720.\n",
        ] {
            assert_eq!(found(&run(control, body)), [], "{control} {body}");
        }
    }
}

#[test]
fn a_turn_after_the_last_move_is_looked_at_too() {
    let o = haas("G0 X-20. Y0. Z14.\nG0 Z10.\nG0 A90.\n");
    assert!(found(&o).contains(&("a-turns-low", FIRST + 2)));
}

#[test]
fn a_holder_or_a_cutter_that_touches_the_chuck_is_an_error() {
    // The tip is 40 mm below the holder (radius 15), so at Z-15 the holder is at Z25. At X-36 it is
    // over the chuck's face (X-50) up to Y-20 + sqrt(15^2 - 14^2) = Y-14.61, where the chuck (radius
    // 30) is 26.20 high. At X-34 it is beside the chuck.
    let beside = |x: &str| format!("G0 A90.\nG0 X{x} Y-20.\nG0 Z-15.\nG0 Z40.\n");
    let o = haas(&beside("-36."));
    assert_eq!(
        found(&o)[0],
        ("chuck-hit", FIRST + 2),
        "{:?}",
        o.report.issues
    );
    // On the way down and on the way up.
    assert_eq!(o.report.bar.as_ref().unwrap().chuck_hits, 2);
    let said = text(&o, "chuck-hit");
    assert!(
        said.contains("the holder goes into the chuck") && said.ends_with("A90)"),
        "{said}"
    );
    assert_eq!(found(&haas(&beside("-34."))), []);
    // The cutter itself, in a cut that goes too far.
    let o = haas("G0 X5. Y0.\nG0 Z12.\nG1 X-48. F300.\nG0 Z40.\n");
    assert!(text(&o, "chuck-hit").contains("the cutter goes into the chuck, 18.000 mm deep"));
}

#[test]
fn the_tailstock_is_at_the_other_end() {
    let given = Setup {
        tailstock: round(16.0, 0.0),
        ..setup(BAR)
    };
    let p = format!("{START}G0 X-10. Y0.\nG0 Z15.\nG1 Z6. F200.\nG1 X-1.\nG0 Z30.\nM30\n");
    let o = go("haas", &p, &given, None);
    // The tailstock's top is at Z8.
    assert!(text(&o, "tailstock-hit").contains("2.000 mm deep"));
    let bar = o.report.bar.as_ref().unwrap();
    // The cut and the way up from it.
    assert_eq!((bar.chuck_hits, bar.tailstock_hits), (0, 2));
}

#[test]
fn a_rapid_and_a_shank_in_the_bar_are_errors_at_each_angle() {
    let o = haas("G0 A60.\nG0 X-20. Y0.\nG0 Z12.\nG0 Z30.\n");
    assert_eq!(found(&o), [("rapid-into-stock", FIRST + 2)]);
    assert!(text(&o, "rapid-into-stock").ends_with("(A60)"));
    // T2 has 8 mm of flute: at Z4 the bar's top (Z14) is 2 mm over them.
    let slot = "G0 A60.\nG0 X10. Y0.\nG0 Z4.\nG1 X-20. F200.\nG0 Z30.\n";
    let p = format!("{START}{slot}M30\n").replace("T1", "T2");
    let o = go("haas", &p, &setup(BAR), None);
    assert_eq!(found(&o), [("shank-into-stock", FIRST + 3)]);
    let said = text(&o, "shank-into-stock");
    assert!(
        said.contains("2.000 mm above the flutes") && said.ends_with("(A60)"),
        "{said}"
    );
}

#[test]
fn a_tip_that_comes_out_below_the_bar_is_an_error_unless_it_is_allowed() {
    let p = format!("{START}G0 X-20. Y0.\nG0 Z15.\nG1 Z-15.5 F200.\nG0 Z30.\nM30\n");
    let o = go("haas", &p, &setup(BAR), None);
    let rules: Vec<_> = found(&o).iter().map(|f| f.0).collect();
    assert!(rules.contains(&"past-far-side"), "{rules:?}");
    let said = text(&o, "past-far-side");
    assert!(
        said.contains("1.500 mm below the bar") && said.contains("--through 1.500"),
        "{said}"
    );
    let given = Setup {
        through: 1.5,
        ..setup(BAR)
    };
    let o = go("haas", &p, &given, None);
    assert!(!found(&o).iter().any(|f| f.0 == "past-far-side"));
}

#[test]
fn what_was_not_checked_is_said() {
    let bare = Setup {
        chuck: None,
        nose: None,
        ..setup(BAR)
    };
    let p = format!("{START}G0 X-20. Y0.\nM30\n").replace("T1", "T4");
    let o = go("haas", &p, &bare, None);
    let rules: Vec<_> = o
        .report
        .issues
        .iter()
        .map(|i| (i.rule, i.severity))
        .collect();
    for want in [
        ("chuck-not-checked", Severity::Warning),
        ("spindle-nose-not-checked", Severity::Note),
        ("holder-not-checked", Severity::Note),
        ("shank-not-checked", Severity::Note),
        ("a-direction", Severity::Note),
    ] {
        assert!(rules.contains(&want), "{want:?} {rules:?}");
    }
    // A nose with no holder under it would check nothing.
    let mut cfg = config("haas");
    cfg.tools.clear();
    assert!(run_indexed(&p, "a.nc", None, &cfg, &[], &setup(BAR)).is_err());
}

/// The angle that the only cut of `body` is made at, or the errors.
fn angle(control: &str, body: &str) -> Result<String, Vec<(&'static str, usize)>> {
    let cut = "G0 X-20. Y0.\nG0 Z12.\nG0 Z30.\n";
    let o = go(
        control,
        &format!("{START}{body}{cut}M30\n"),
        &setup(BAR),
        None,
    );
    let errors: Vec<_> = found(&o);
    let own = |f: &&(&str, usize)| f.0 != "rapid-into-stock";
    if errors.iter().any(|f| own(&f)) {
        return Err(errors.into_iter().filter(|f| own(&f)).collect());
    }
    let said = text(&o, "rapid-into-stock");
    Ok(said[said.rfind('(').unwrap()..].to_string())
}

#[test]
fn the_angle_is_read_in_g90_and_g91() {
    for (body, want) in [
        ("G0 A90.\n", "(A90)"),
        ("G0 A90.\nG91 G0 A-30.\nG90\n", "(A60)"),
        ("G91 G0 A-30.\nG90\n", "(A330)"),
        ("G0 A450.\n", "(A90)"),
        ("A45.\n", "(A45)"),
        ("G0 A22.5\n", "(A22.5)"),
    ] {
        for control in [
            "haas", "linuxcnc", "tormach", "mach3", "mach4", "centroid", "grblhal",
        ] {
            let got = angle(control, body);
            assert_eq!(got.as_deref(), Ok(want), "{control} {body}");
        }
    }
    assert_eq!(angle("haas", "G0 A-90.\n").as_deref(), Ok("(A270)"));
}

#[test]
fn an_a_word_that_is_not_a_plain_turn_is_an_error() {
    let not = "axis-not-simulated";
    for body in [
        "G1 A90. F100.\n",
        "G1 X-10. A90. F100.\n",
        "G2 X-10. Y0. I1. J0. A90. F100.\n",
        "G81 X-10. Y0. Z10. R20. A90. F100.\n",
        "G4 P1. A90.\n",
        "G0 B90.\n",
        "G0 C90.\n",
        "G0 U1.\n",
        "G0 V1.\n",
        "G0 W1.\n",
        // The sign can be the direction (B-64697EN/01 p.212).
        "G0 A-90.\n",
    ] {
        let got = angle("fanuc", body).unwrap_err();
        assert!(got.contains(&(not, FIRST)), "{body} {got:?}");
    }
    // No decimal point: the control may read 0.001 degree (Haas Workbook p.30).
    assert!(
        angle("haas", "G0 A90\n")
            .unwrap_err()
            .contains(&(not, FIRST))
    );
    assert_eq!(angle("linuxcnc", "G0 A90\n").as_deref(), Ok("(A90)"));
    // G93 stays an error.
    let g93 = angle("linuxcnc", "G93 G1 X-10. A90. F2.\n").unwrap_err();
    assert!(g93.contains(&(not, FIRST)), "{g93:?}");
}

#[test]
fn an_angle_that_is_not_known_cuts_nothing_and_is_an_error() {
    let got = angle("haas", "G1 X-10. A90. F100.\n").unwrap_err();
    // Its own error says that nothing is cut or checked after it (#208).
    assert_eq!(got, [("axis-not-simulated", FIRST)]);
    // The next plain angle is known again.
    let got = angle("haas", "G28 G91 A0.\nG90 G0 A90.\n");
    assert_eq!(got.as_deref(), Ok("(A90)"));
}

#[test]
fn a_move_to_a_machine_position_that_turns_a_is_said() {
    let said = |body: &str, rule: &str| {
        let o = haas(body);
        let one = o.report.issues.iter().find(|i| i.rule == rule).cloned();
        (one.map(|i| (i.line, i.severity)), found(&o))
    };
    // A bare G28 moves every axis.
    let (bare, _) = said("G91 G28\nG90 G0 A0.\n", "a-goes-home");
    assert_eq!(bare, Some((FIRST, Severity::Warning)));
    let (own, rest) = said("G91 G28 Z0.\nG28 A0.\nG90 G0 A0.\n", "a-goes-home");
    // The height at both turns is not known (`indexed_heights.rs`).
    let open = [1, 2].map(|k| ("a-turn-not-judged", FIRST + k));
    assert_eq!(own, Some((FIRST + 1, Severity::Note)));
    assert_eq!(rest, open);
    let (none, _) = said("G91 G28 Z0.\nG90 G0 A0.\n", "a-goes-home");
    assert_eq!(none, None);
    // A cut before the next angle is an error.
    let (_, rest) = said(
        "G91 G28 A0.\nG90 G0 X-20. Y0.\nG0 Z12.\nG0 Z30.\n",
        "a-goes-home",
    );
    assert_eq!(rest, [("a-not-known", FIRST + 2)]);
    // A tool change with an A in its block, and what a Haas setting can do.
    let (change, _) = said("G0 Z40.\nT2 M6 A90.\nG0 A0.\n", "a-tool-change");
    assert!(change.is_some());
}

#[test]
fn a_cut_before_the_first_angle_and_two_work_offsets_are_said() {
    let p =
        "G21 G90 G17 G54\nT1 M6\nS5000 M3\nG0 Z30.\nG0 X-20. Y0.\nG1 Z12. F100.\nG0 Z30.\nM30\n";
    let o = go("haas", p, &setup(BAR), None);
    assert!(found(&o).contains(&("a-not-set", 6)), "{:?}", found(&o));
    let o = haas("G55 G0 A180.\nG0 X-20. Y0.\n");
    assert_eq!(found(&o), [("a-work-offsets", 0)]);
    assert!(text(&o, "a-work-offsets").contains("G54, G55"));
}

#[test]
fn without_the_direction_or_on_other_controls_nothing_runs() {
    let given = Setup {
        a90_top: None,
        ..setup(BAR)
    };
    let try_on = |control: &str, given: &Setup| {
        let cfg = {
            let mut cfg = config(control);
            cfg.tools = gcode_sim::tools::parse_table(common::bar::TOOLS).unwrap();
            cfg
        };
        run_indexed(START, "a.nc", None, &cfg, &[], given).map(|o| o.report.pass)
    };
    assert!(
        try_on("linuxcnc", &given)
            .unwrap_err()
            .contains("--a90-top")
    );
    assert!(try_on("fanuc", &given).is_err());
    assert_eq!(try_on("haas", &given), Ok(true));
    for control in ["grbl", "mazak", "okuma", "sinumerik"] {
        let e = try_on(control, &setup(BAR)).unwrap_err();
        assert!(e.contains(control), "{e}");
    }
}

#[test]
fn without_a_bar_an_a_word_is_the_error_that_it_was() {
    let p = format!("{START}G0 A90.\nM30\n");
    let o = common::run("haas", &p, None);
    let own = o
        .report
        .issues
        .iter()
        .filter(|i| i.rule == "axis-not-simulated");
    let own: Vec<_> = own.collect();
    assert_eq!(own.iter().map(|i| i.line).collect::<Vec<_>>(), [5, 6]);
    assert!(own[0].text.contains("--bar") && own[0].text.contains("web page"));
}
