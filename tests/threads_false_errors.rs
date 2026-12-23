//! Taps and thread mills after #16 (#118): a Haas tapping cycle that starts the spindle itself, how a
//! Mazak reads F in G94 when the user says it, and a thread mill that cuts the wrong wall first.
//! Provenance: our own programs; the thread sizes are the public ISO metric ones.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, tools};

fn run(control: &str, table: &str, text: &str) -> Outcome {
    let c = Config {
        tools: tools::parse_table(table).unwrap(),
        ..config(control)
    };
    gcode_sim::run(text, "threads.nc", None, &c).unwrap()
}

fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

/// A drilled hole, then T8 with the line `spindle` (8) and the lines `tap` (from 10).
fn tapped(spindle: &str, tap: &str) -> String {
    format!(
        "G21 G90 G17 G94\nT4 M6\nS2000 M3\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-9. R1. F100.\nG80\nT8 M6\n{spindle}\nG0 X0. Y0. Z5.\n{tap}\nG80\nG0 Z5.\nM30\n"
    )
}

const TAP: &str = "4 drill 5 angle=118\n8 tap 6 pitch=1";
const G84: &str = "G84 X0. Y0. Z-6. R1. F500.";

#[test]
fn a_haas_tapping_cycle_starts_the_spindle_itself() {
    for code in ["G84", "G74"] {
        let tap = G84.replace("G84", code);
        for spindle in ["S500", "S500 M5", "S500 M3"] {
            let o = run("haas", TAP, &tapped(spindle, &tap));
            assert!(o.report.pass, "{code} {spindle}: {:?}", o.report.issues);
        }
        // The S may stand in the block of the cycle.
        let o = run("haas", TAP, &tapped("M8", &format!("{tap} S500")));
        assert!(o.report.pass, "{code}: {:?}", o.report.issues);
        // With no speed there is nothing to turn it at.
        let o = run("haas", TAP, &tapped("S0", &tap));
        assert!(errors(&o).contains(&("cut-spindle-off", 10)), "{code}");
        // The other controls have no such fact.
        for control in ["fanuc", "linuxcnc", "centroid"] {
            let o = run(control, TAP, &tapped("S500", &tap));
            assert_eq!(errors(&o), [("cut-spindle-off", 10)], "{control} {code}");
        }
    }
    let none = tapped("M8", G84).replace("S2000 ", "");
    assert!(errors(&run("haas", TAP, &none)).contains(&("cut-spindle-off", 10)));
}

#[test]
fn a_haas_tapping_cycle_does_not_start_the_spindle_for_the_next_cut() {
    // A drill in the tapping cycle turns there; the G1 after G80 has no M3 before it.
    let table = "4 drill 5 angle=118\n8 drill 6 angle=118";
    let text = tapped("S500 M5", &format!("{G84}\nG80\nG1 Z-9. F100."));
    assert_eq!(
        errors(&run("haas", table, &text)),
        [("cut-spindle-off", 12)]
    );
}

#[test]
fn a_mazak_tap_in_g94_needs_the_users_word_for_f() {
    let tap = |f: &str| format!("{TAP}{f}");
    let feed = tapped("S500 M3", G84);
    let pitch = tapped("S500 M3", &G84.replace("F500.", "F1."));
    let wrong = [("thread-pitch", 10)];
    // Without the option nothing is guessed.
    assert_eq!(errors(&run("mazak", &tap(""), &feed)), wrong);
    assert_eq!(errors(&run("mazak", &tap(""), &pitch)), wrong);
    for (f, good, bad) in [(" f=feed", &feed, &pitch), (" f=pitch", &pitch, &feed)] {
        let o = run("mazak", &tap(f), good);
        assert!(o.report.pass, "{f}: {:?}", o.report.issues);
        assert_eq!(o.report.run.threads[0].pitch_mm, Some(1.0));
        assert_eq!(errors(&run("mazak", &tap(f), bad)), wrong, "{f}");
        // In G95 F is the pitch either way.
        let turn = tapped(
            "S500 M3",
            &G84.replace("G84", "G95 G84").replace("F500.", "F1."),
        );
        assert!(run("mazak", &tap(f), &turn).report.pass, "{f}");
    }
    // A parameter sets G94 or G95 at power-on, so a feed needs the G94 in the program.
    let unset = |p: &str| p.replace("G17 G94", "G17");
    assert_eq!(errors(&run("mazak", &tap(" f=feed"), &unset(&feed))), wrong);
    assert!(run("mazak", &tap(" f=pitch"), &unset(&pitch)).report.pass);
}

#[test]
fn a_mazak_tap_with_two_h_words_is_not_read_in_one_way() {
    // H decides too, so one word of the user cannot hold for both.
    let two = |h: &str| {
        let more = format!("{G84} H1\n{}{h}", G84.replace("X0.", "X0. "));
        let table = format!("{TAP} f=feed");
        errors(&run("mazak", &table, &tapped("S500 M3", &more)))
    };
    assert_eq!(two(" H1"), []);
    assert_eq!(two(" H0"), [("thread-pitch", 11)]);
    assert_eq!(two(""), [("thread-pitch", 11)]);
}

#[test]
fn a_mazak_cycle_block_that_taps_no_hole_still_gives_its_h() {
    // L0 stores the words of the cycle; the hole is in the block after it.
    let table = format!("{TAP} f=feed");
    let stored = |h: &str| {
        let more = format!("{G84} H1\nG80\nG84 Z-6. R1. F500. {h} L0\nX0. Y0.");
        errors(&run("mazak", &table, &tapped("S500 M3", &more)))
    };
    assert_eq!(stored("H1"), []);
    assert_eq!(stored("H0"), [("thread-pitch", 13)]);
    assert_eq!(stored(""), [("thread-pitch", 13)]);
    // The first cycle of the tap may be the stored one.
    let first = |h: &str| {
        let more = format!("G84 Z-6. R1. F500. H1 L0\nX0. Y0.\nG80\n{G84} {h}");
        errors(&run("mazak", &table, &tapped("S500 M3", &more)))
    };
    assert_eq!(first("H1"), []);
    assert_eq!(first("H0"), [("thread-pitch", 13)]);
}

#[test]
fn the_f_field_is_for_taps_only() {
    for bad in [
        "8 tap 6 pitch=1 f=other",
        "8 tap 6 pitch=1 f=feed f=pitch",
        "8 flat 6 f=feed",
        "8 threadmill 6 pitch=1 f=pitch",
    ] {
        assert!(tools::parse_table(bad).is_err(), "{bad}");
    }
}

/// A hole of 10.2 mm to Z-8, then `lines` with a thread mill of 10 mm (M12x1.75), from line 13.
fn milled(lines: &str) -> Outcome {
    milled_at(config("linuxcnc").chord, lines)
}

/// [`milled`] with the chords of its arcs this near to them (mm).
fn milled_at(chord: f64, lines: &str) -> Outcome {
    let text = format!(
        "G21 G90 G17\nT1 M6\nS5000 M3\nG0 X0 Y0 Z5\nG1 Z-8 F200\nG1 X2.04\nG3 I-2.04\nG1 X0\nG0 Z5\nT6 M6\nS3000 M3\nG0 X0 Y0 Z5\n{lines}\nG0 Z5\nM30\n"
    );
    let c = Config {
        tools: tools::parse_table("1 flat 6.12\n6 threadmill 10 pitch=1.75").unwrap(),
        chord,
        ..config("linuxcnc")
    };
    gcode_sim::run(&text, "threads.nc", None, &c).unwrap()
}

const TURN: &str = "G3 Z-4.25 I-0.975\nG1 X0";

#[test]
fn a_close_fitting_mill_that_cuts_the_wrong_wall_first_is_an_error() {
    for wrong in [
        // Straight through the axis, and beside it.
        "G1 X-0.975\nG1 X0.975",
        "G1 X-0.585 Y0.78\nG1 X0.975 Y0",
        // In two feeds, and by an arc.
        "G1 X-0.975\nG1 X-0.3\nG1 X0.975",
        "G1 X-0.975\nG3 X0.975 Y0 R1.5",
    ] {
        let o = milled(&format!("G1 Z-6 F300\n{wrong}\n{TURN}"));
        assert_eq!(errors(&o), [("thread-pitch", 14)], "{wrong}");
        assert_eq!(o.report.run.threads_count, 1);
    }
}

#[test]
fn a_straight_way_from_wall_to_wall_is_seen_at_its_nearest_point() {
    // Both ends of the short move are at the wall; its middle is 0.0107 mm nearer to the axis.
    for way in ["G1 X0.975 Y0", "G1 X0.9534 Y0.1435\nG1 X0.975 Y0"] {
        let o = milled(&format!("G1 Z-6 F300\nG1 X0.9318 Y0.287\n{way}\n{TURN}"));
        assert_eq!(errors(&o), [("thread-pitch", 14)], "{way}");
    }
    // Nearer by less than 0.01 mm is no other wall.
    let near = "G1 Z-6 F300\nG1 X0.9428 Y0.2486\nG1 X0.975 Y0";
    let o = milled(&format!("{near}\n{TURN}"));
    assert!(o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn an_arc_from_wall_to_wall_is_seen_at_its_nearest_point() {
    // The arc comes 0.0126 mm nearer to the axis between its ends, with chords of every size.
    for chord in [0.0002, 0.002, 0.05] {
        let go = |way: &str| {
            let lines = format!("G1 Z-6 F300\nG1 X0.9318 Y0.287\n{way}\n{TURN}");
            errors(&milled_at(chord, &lines))
        };
        assert_eq!(go("G3 X0.975 Y0 R6"), [("thread-pitch", 14)], "{chord}");
        // This one bends around the axis: it stays at one wall, also where its chord comes nearer.
        assert_eq!(go("G2 X0.975 Y0 R1.1"), [], "{chord}");
    }
}

#[test]
fn an_arc_to_another_wall_after_the_thread_is_seen_too() {
    let go = |way: &str| {
        let lines = format!("G1 Z-6 F300\nG1 X0.975\nG3 Z-4.25 I-0.975\n{way}\nG1 X0 Y0");
        errors(&milled(&lines))
    };
    assert_eq!(go("G2 X0.9318 Y0.287 R6"), [("thread-pitch", 16)]);
    assert_eq!(go("G3 X0.9318 Y0.287 R1.1"), []);
}

#[test]
fn a_way_in_that_only_goes_out_to_the_wall_passes() {
    for lead in [
        "G1 X0.975",
        "G1 X0.5\nG1 X0.975",
        // A half circle from the axis, and a quarter circle from beside it.
        "G3 X0.975 Y0 I0.4875",
        "G1 X0.4875 Y-0.4875\nG3 X0.975 Y0 J0.4875",
    ] {
        let o = milled(&format!("G1 Z-6 F300\n{lead}\n{TURN}"));
        assert!(o.report.pass, "{lead}: {:?}", o.report.issues);
    }
}

#[test]
fn a_mill_that_feeds_in_to_a_boss_passes() {
    // From outside, straight and by an arc: that way is towards the axis, and right.
    for lead in ["G1 X7.25 F300", "G1 X10 Y-2.75 F300\nG2 X7.25 Y0 J2.75"] {
        let text = format!(
            "G21 G90 G17\nT5 M6\nS5000 M3\nG0 X26 Y0 Z5\nG1 Z-6 F200\nG1 X10\nG2 I-10\nG0 Z5\nT6 M6\nS3000 M3\nG0 X14 Y0 Z5\nG0 Z-5\n{lead}\nG2 Z-3.5 I-7.25\nG2 Z-2 I-7.25\nG1 X12\nG0 Z5\nM30\n"
        );
        let o = run("linuxcnc", "5 flat 10\n6 threadmill 6 pitch=1.5", &text);
        assert!(o.report.pass, "{lead}: {:?}", o.report.issues);
    }
}
