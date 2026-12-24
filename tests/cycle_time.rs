//! Where a program spends its time (#21): each time against one worked out by hand, and a note for
//! what has none. Provenance: our own hand-written programs; the rules are ncfacts claims (pages in
//! `src/pace.rs`).

mod common;

use common::{config, run};
use gcode_sim::Outcome;
use gcode_sim::cycle_time::{CycleTime, LONGEST, Machine, What, cycle_time};
use gcode_sim::operations::operations;

/// The table of a run, with rapids at 6000 mm/min (100 mm/s) and 5 s for a tool change.
fn table(o: &Outcome, text: &str) -> CycleTime {
    let machine = Machine {
        rapid_mm_min: Some([6000.0; 3]),
        tool_change_s: Some(5.0),
    };
    let (ops, _) = operations(text, &o.program, usize::MAX);
    cycle_time(
        &o.program,
        &o.report.run.met,
        &ops,
        &machine,
        o.report.errors,
    )
}

fn time(control: &str, text: &str) -> CycleTime {
    table(&run(control, text, None), text)
}

#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "{got} s, not {want} s");
}

#[track_caller]
fn noted(t: &CycleTime, text: &str) {
    assert!(t.notes.iter().any(|n| n.contains(text)), "{:?}", t.notes);
}

/// T1, 6 mm flat, on the 40 x 40 x 10 stock, at X-30 Y0 and Z5.
const START: &str = "G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z5.\n";

#[test]
fn cutting_air_rapid_and_tool_change_are_apart() {
    // 6 mm down in air beside the stock (3.6 s), 60 mm across it (36 s), then the same way back,
    // which cuts nothing (36 s), and a rapid of 60 mm in X and 6 in Z together (0.6 s).
    let text = format!("{START}G1 Z-1. F100.\nX30.\nX-30.\nG0 X30. Z5.\nM30\n");
    let t = time("linuxcnc", &text);
    near(t.total.cutting_s, 36.0);
    near(t.total.air_s, 39.6);
    near(t.total.rapid_s, 0.6);
    near(t.total.tool_change_s, 5.0);
    near(t.total.dwell_s, 0.0);
    near(t.total.total_s, 81.2);
    assert_eq!(t.feed_moves_without_time, 0);
    let long: Vec<_> = (t.longest.iter())
        .map(|s| (s.what, s.first_line, s.last_line))
        .collect();
    assert_eq!(
        long,
        [
            (What::Cutting, 6, 6),
            (What::Air, 7, 7),
            (What::Air, 5, 5),
            (What::Rapid, 8, 8)
        ]
    );
}

#[test]
fn an_axis_with_a_slow_rapid_decides() {
    let text = format!("{START}G0 X30. Z15.\nM30\n");
    let o = run("linuxcnc", &text, None);
    let mut machine = Machine::default();
    machine.set_rapid("6000,6000,600").unwrap();
    let t = cycle_time(&o.program, &o.report.run.met, &[], &machine, 0);
    // 60 mm in X take 0.6 s, 10 mm in Z take 1 s.
    near(t.total.rapid_s, 1.0);
    assert!(!t.machine.rapid_assumed && t.machine.tool_change_assumed);
    for bad in ["", "0", "-1", "a", "1,2", "1,2,0", "inf", "nan"] {
        assert!(machine.set_rapid(bad).is_err(), "{bad}");
    }
    assert!(machine.set_tool_change(-1.0).is_err());
    assert!(machine.set_tool_change(f64::NAN).is_err());
    assert!(machine.set_tool_change(0.0).is_ok());
}

#[test]
fn inch_feed_for_each_turn_and_inverse_time() {
    // 1 inch at 10 inch/min.
    let inch = "G20 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-2. Y0. Z1.\nG1 X-1. F10.\nM30\n";
    near(time("linuxcnc", inch).total.air_s, 6.0);
    // 60 mm at 0.1 mm a turn and 1000 turns/min.
    let turn = format!("{START}G95 G1 X30. F0.1\nM30\n");
    near(time("linuxcnc", &turn).total.air_s, 36.0);
    // Under G96 the turns are not known.
    let surface = format!("{START}G96 S100\nG95 G1 X30. F0.1\nM30\n");
    let t = time("linuxcnc", &surface);
    assert_eq!(t.feed_moves_without_time, 1);
    noted(&t, "Feed moves with no time: 1, the first at line 6.");
    // G93 F2 is half a minute, whatever the length, and an arc is one block of many moves.
    let inverse = format!("{START}G93 G1 X30. F2.\nG2 X40. Y0. I5. J0. F4.\nG1 X50.\nM30\n");
    let t = time("linuxcnc", &inverse);
    near(t.total.air_s, 30.0 + 15.0);
    // The last block has no F of its own.
    assert_eq!(t.feed_moves_without_time, 1);
}

#[test]
fn a_feed_that_the_program_does_not_give_is_not_silent() {
    let t = time("linuxcnc", &format!("{START}G1 X30.\nM30\n"));
    near(t.total.air_s, 0.0);
    assert_eq!(t.feed_moves_without_time, 1);
    noted(&t, "Feed moves with no time: 1, the first at line 5.");
    // A new feed mode drops the old F.
    let text = format!("{START}G1 X30. F100.\nG95\nX-30.\nG94\nX30.\nM30\n");
    assert_eq!(time("linuxcnc", &text).feed_moves_without_time, 2);
    // No G94: said, but not on a control whose manual gives G94 at power-on.
    let text = "G21 G90 G17\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z5.\nG1 X30. F100.\nM30\n";
    noted(&time("linuxcnc", text), "before any G93, G94 or G95: 1,");
    let haas = time("haas", text);
    assert!(!haas.notes.iter().any(|n| n.contains("before any G93")));
    near(haas.total.air_s, 36.0);
}

#[test]
fn a_dwell_has_the_unit_of_its_control() {
    let dwell = |control: &str, g4: &str| {
        let t = time(control, &format!("{START}{g4}\nM30\n"));
        let unread = t.notes.iter().any(|n| n.contains("Dwells with no time"));
        assert_eq!(unread, t.total.dwell_s == 0.0, "{control} {g4}");
        t.total.dwell_s
    };
    for (control, g4, seconds) in [
        ("linuxcnc", "G4 P2", 2.0),
        ("tormach", "G4 P2.5", 2.5),
        ("centroid", "G4 P2", 2.0),
        ("grblhal", "G4 P2", 2.0),
        ("haas", "G4 P2.", 2.0),
        ("haas", "G4 P500", 0.5),
        ("fanuc", "G4 P500", 0.5),
        ("fanuc", "G4 X2.", 2.0),
        ("mach4", "G4 P500", 0.5),
        ("mach4", "G4 P2.", 2.0),
        // A setting, or no fact: said, not guessed.
        ("fanuc", "G4 P2.5", 0.0),
        ("mach3", "G4 P2", 0.0),
        ("mazak", "G4 X2.", 0.0),
    ] {
        near(dwell(control, g4), seconds);
    }
}

#[test]
fn a_hole_has_its_dwell_and_a_peck_is_said() {
    // Two holes, 5.5 s each: 11 mm from R1 to Z-10 at 120 mm/min, and 0.5 s at the bottom.
    let text = "G21 G90 G17 G94\nT4 M6\nS1000 M3\nG0 X0. Y0. Z5.\n\
                G99 G82 X0. Y0. Z-10. R1. P0.5 F120.\nX10.\nG80\nM30\n";
    let t = time("linuxcnc", text);
    near(t.total.cutting_s, 11.0);
    near(t.total.dwell_s, 1.0);
    // G81 has no dwell on LinuxCNC, so its P is not one that is read.
    let t = time("linuxcnc", &text.replace("G82", "G81"));
    near(t.total.dwell_s, 0.0);
    noted(&t, "Dwells with no time: 2,");
    let peck = time(
        "linuxcnc",
        &text.replace("G82", "G83").replace("P0.5", "Q2."),
    );
    noted(&peck, "Holes of G73 or G83: 2,");
}

#[test]
fn a_tapping_feed_is_the_pitch_and_cuts_both_ways() {
    let mut cfg = config("linuxcnc");
    let tools = "units mm\n1 drill 5 angle=118\n2 tap 6 pitch=1\n";
    cfg.tools = gcode_sim::tools::parse_table(tools).unwrap();
    let text = "G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X0 Y0 Z5\nG1 Z-9.5 F500\nG0 Z5\n\
                T2 M6\nS300 M3\nG0 X0 Y0 Z2\nG33.1 Z-4 K1\nG0 Z5\nM30\n";
    let o = gcode_sim::run(text, "tap.nc", None, &cfg).unwrap();
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let t = table(&o, text);
    // 6 mm down and 6 up at 1 mm a turn and 300 turns/min.
    near(t.by_tool[1].time.cutting_s, 2.4);
    near(t.by_tool[1].time.air_s, 0.0);
    assert_eq!(t.feed_moves_without_time, 0);
}

#[test]
fn tools_and_operations_each_have_their_row() {
    let text = "G21 G90 G17 G94\n(OPERATION: Left)\nT1 M6\nS1000 M3\nG4 P1\nG0 X-30. Y0. Z5.\n\
                G1 X30. F600.\n(OPERATION: Right)\nG1 X-30. F300.\nT5 M6\nM3\nG4 P2\n\
                G0 X-30. Y0. Z5.\nG1 X30. F600.\nT5 M6\nM0\nM30\n";
    let t = time("linuxcnc", text);
    let tools: Vec<_> = t.by_tool.iter().map(|r| r.tool).collect();
    assert_eq!(tools, [Some(1), Some(5)]);
    near(t.by_tool[0].time.total_s, 5.0 + 1.0 + 6.0 + 12.0);
    near(t.by_tool[1].time.total_s, 5.0 + 2.0 + 6.0);
    let ops: Vec<_> = (t.by_operation.iter())
        .map(|r| (r.name.as_str(), r.tool, r.first_line))
        .collect();
    assert_eq!(
        ops,
        [
            ("Left", Some(1), 6),
            ("Right", Some(1), 9),
            ("T5", Some(5), 13)
        ]
    );
    near(t.by_operation[0].time.total_s, 5.0 + 1.0 + 6.0);
    near(t.by_operation[1].time.total_s, 12.0);
    near(t.by_operation[2].time.total_s, 5.0 + 2.0 + 6.0);
    let sum: f64 = t.by_operation.iter().map(|r| r.time.total_s).sum();
    near(sum, t.total.total_s);
    // The second T5 M6 changes nothing, and nobody knows how long M0 stops.
    noted(&t, "M6 for the tool that is in the spindle: 1,");
    noted(&t, "Program stops (M0 or M1): 1,");
}

#[test]
fn at_most_ten_stretches_and_a_subprogram_names_its_call() {
    let mut text = String::from("O1\nG21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z50.\n");
    for k in 1..=12 {
        text.push_str(&format!("G1 X{}. F600.\nG0 X-30.\n", 10 * k));
    }
    text.push_str("M98 P9\nM30\nO9\nG1 X200. F600.\nG1 X210.\nM99\n");
    let t = time("fanuc", &text);
    assert_eq!(t.longest.len(), LONGEST);
    let sorted = t.longest.windows(2).all(|w| w[0].seconds >= w[1].seconds);
    assert!(sorted, "{:?}", t.longest);
    let first = &t.longest[0];
    near(first.seconds, 24.0);
    assert_eq!((first.first_line, first.last_line), (33, 34));
    assert_eq!(first.called_at, Some(30));
}

#[test]
fn a_compensated_move_keeps_the_feed_of_its_own_block() {
    // Each move is cut when the next is read: F600 is of the 60 mm along Y, F60 of the way out.
    let text = "G21 G90 G17 G94\nT1 M6\nS1000 M3\nG0 X-50. Y-30. Z5.\n\
                G41 D1 G1 X-40. F6000.\nG1 Y30. F600.\nG40 G1 X-60. F60.\nM30\n";
    let o = run("linuxcnc", text, None);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let slow: Vec<_> = (o.program.moves.iter().enumerate())
        .filter(|(_, m)| m.line == 6)
        .collect();
    assert!(!slow.is_empty());
    let pace = |i: usize| (o.program.clock.paces.iter().rfind(|p| p.0 <= i)).map(|p| p.1);
    for (i, _) in slow {
        assert_eq!(pace(i), Some(gcode_sim::pace::Pace::PerMinute(600.0)));
    }
}

#[test]
fn a_tool_with_no_shape_has_its_own_column() {
    let text = "G21 G90 G17 G94\nT77 M6\nS1000 M3\nG0 X-30. Y0. Z5.\nG1 X30. F600.\nM30\n";
    let t = time("linuxcnc", text);
    near(t.total.feed_no_shape_s, 6.0);
    near(t.total.air_s + t.total.cutting_s, 0.0);
    noted(&t, "Errors in the program: 1.");
}

#[test]
fn okuma_and_sinumerik_have_times_too() {
    // The F of an Okuma dwell is its time, not a feed.
    let okuma = "G21 G90 G17 G94\nG15 H1\nT1 M6\nG56 H1\nS1000 M3\nG0 X-30. Y0. Z5.\n\
                 G1 X30. F600.\nG4 F2.\nG1 X-30.\nM2\n";
    let t = time("okuma", okuma);
    near(t.total.air_s, 12.0);
    near(t.total.dwell_s, 2.0);
    near(t.total.tool_change_s, 5.0);
    let sinumerik = "G710 G90 G17 G94 G54\nT1\nM6\nD1\nS1000 M3\nG0 X-30 Y0 Z5\n\
                     G1 X30 F600\nG4 F2\nG1 X-30\nG4 S10\nM30\n";
    let t = time("sinumerik", sinumerik);
    near(t.total.air_s, 12.0);
    near(t.total.dwell_s, 2.0);
    near(t.total.tool_change_s, 5.0);
    noted(&t, "Dwells with no time: 1,");
    noted(&t, "Feed moves on SINUMERIK: 2,");
}
