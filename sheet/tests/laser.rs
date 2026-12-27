//! Grbl laser programs (#25): when the beam burns, what the control refuses, and marks.
//! Provenance: our own programs, and CamCraft output (tests/fixtures/PROVENANCE.md).

mod common;

use common::*;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report, run};

fn laser() -> Config {
    Config {
        control: "grbl-laser".into(),
        sheet: Some(Sheet {
            min: [-10.0, -10.0],
            max: [50.0, 30.0],
        }),
        resolution: Some(0.2),
        offset_path: true,
        ..config()
    }
}

fn marking(cut_power: f64) -> Config {
    Config {
        process: ProcessOptions {
            cut_power: Some(cut_power),
            ..ProcessOptions::default()
        },
        ..laser()
    }
}

fn read(text: &str, cfg: &Config) -> Report {
    run(text, "laser.nc", cfg).unwrap().report
}

/// A part of 19 by 14 mm (a kerf of 1 mm on a path of 20 by 15), from a pierce outside of it.
const OUTLINE: &str = "G0 X10. Y20.\nG1 F1000.\nM3 S800\nG4 P0.4\nM4 S800\nG1 Y15.\nX20.\nY0.\nX0.\nY15.\nX10.\nY18.\nM5\n";

fn program(body: &str) -> String {
    format!("G21 G90 G94 G17 G40\nM5\nG54\n{body}M30\n")
}

fn with(old: &str, new: &str) -> String {
    assert!(OUTLINE.contains(old), "{old}");
    program(&OUTLINE.replacen(old, new, 1))
}

const NONE: [&str; 0] = [];

/// No page at hand says that a `;` starts a comment on Grbl (#204).
#[test]
fn words_after_a_semicolon_are_a_warning() {
    for (line, count) in [("X20. ; G0 X5.\n", 1), ("X20. ; right side\n", 0)] {
        let r = read(&with("X20.\n", line), &laser());
        let own = r.issues.iter().filter(|i| i.rule == "second-block");
        assert_eq!(own.count(), count, "{line}");
    }
}

#[test]
fn camcraft_plates_come_out_in_size() {
    for (name, size_mm, area) in [
        // A square hole of 10 mm.
        ("laser_holed_plate.nc", [40.0, 40.0], 1500.0),
        // A hole of 20 mm across.
        ("plate.nc", [100.0, 60.0], 5685.8),
        ("plate_inch.nc", [100.0, 60.0], 5685.8),
    ] {
        let path = format!(
            "{}/../tests/fixtures/laser/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let cfg = Config {
            sheet: None,
            kerf: Some(0.2),
            resolution: None,
            ..laser()
        };
        let r = read(&std::fs::read_to_string(path).unwrap(), &cfg);
        assert_eq!(rules(&r), NONE, "{name}: {:?}", r.issues);
        assert_eq!(r.process, "laser");
        let parts = of(&r, Kind::Part);
        assert_eq!(parts.len(), 1, "{name}");
        for (got, want) in size(parts[0]).into_iter().zip(size_mm) {
            assert!((got - want).abs() < 0.02, "{name}: {got}, not {want}");
        }
        assert!((parts[0].area_mm2 - area).abs() < 0.6, "{name}");
        assert_eq!(parts[0].freed_by_cut, Some(2));
        assert_eq!(r.cuts[0].values["pierce_delay_s"], 0.4);
    }
}

#[test]
fn g0_ends_a_cut_and_the_next_feed_move_starts_one() {
    // No M5 between the two parts: G0 puts the beam out and keeps M4 and S.
    let second = "G0 X35. Y20.\nG1 Y15.\nX45.\nY0.\nX25.\nY15.\nX35.\n";
    let r = read(&program(&(OUTLINE.replace("M5\n", "") + second)), &laser());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert_eq!((r.cuts.len(), of(&r, Kind::Part).len()), (2, 2));
}

#[test]
fn a_beam_that_is_off_cuts_nothing_and_is_an_error() {
    for (old, new) in [
        // M5 in place of M4, no M code at all, and an S that was never set.
        ("M3 S800\nG4 P0.4\nM4 S800\n", "M5 S800\n"),
        ("M3 S800\nG4 P0.4\nM4 S800\n", ""),
        ("M3 S800\nG4 P0.4\nM4 S800\n", "M4\n"),
    ] {
        let r = read(&with(old, new), &laser());
        assert_eq!(rules(&r), ["no-cut", "feed-with-head-off"], "{new}");
        assert!(!r.pass);
    }
    // Off for the last side: the part hangs on it.
    let r = read(&with("X0.\nY15.\n", "X0.\nM5\nY15.\nM4\n"), &laser());
    assert!(rules(&r).contains(&"feed-with-head-off"), "{:?}", r.issues);
    assert!(of(&r, Kind::Part).is_empty());
    // S0 is a beam that is off on purpose: said once, and no error by itself.
    let r = read(&with("M5\n", "G1 X12. S0\nX14.\nM5\n"), &laser());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let dark = r.issues.iter().filter(|i| i.rule == "feed-with-s0");
    assert_eq!(dark.count(), 1);
    // But a side cut with S0 leaves the part in the sheet.
    let r = read(&with("Y0.\n", "Y0. S0\n"), &laser());
    assert!(of(&r, Kind::Part).is_empty());
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
}

#[test]
fn a_dwell_with_no_beam_is_no_pierce() {
    for (old, new) in [
        // M4 burns only while the head moves; in G0 mode M3 does not burn.
        ("M3 S800\nG4 P0.4\n", "M4 S800\nG4 P0.4\n"),
        ("G1 F1000.\nM3 S800\n", "F1000.\nM3 S800\n"),
    ] {
        let r = read(&with(old, new), &laser());
        assert_eq!(rules(&r), ["dwell-with-beam-off"], "{new}: {:?}", r.issues);
        assert!(r.pass && !r.cuts[0].values.contains_key("pierce_delay_s"));
    }
    // A dwell in a cut that goes on, and one with the beam off by M5, say nothing.
    for (old, new) in [("X20.\n", "X20.\nG4 P1.\n"), ("G1 F", "G4 P1.\nG1 F")] {
        let r = read(&with(old, new), &laser());
        assert_eq!(rules(&r), NONE, "{new}: {:?}", r.issues);
    }
}

#[test]
fn the_checks_of_plasma_hold_for_the_laser() {
    let square =
        |at: &str| format!("G0 {at}\nM4 S800\nG91\nG1 X2. F900.\nY2.\nX-4.\nY-4.\nX4.\nY2.\nG90\n");
    let r = read(&program(&(square("X6. Y6.") + OUTLINE)), &laser());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let r = read(
        &program(&(OUTLINE.to_string() + &square("X6. Y6."))),
        &laser(),
    );
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    let r = read(&with("X10.\nY18.\n", "X7.5\n"), &laser());
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    let r = read(&with("G0 X10. Y20.", "G0 X10. Y10."), &laser());
    assert!(rules(&r).contains(&"lead-in-part"), "{:?}", r.issues);
    let r = read(&with("Y18.\n", "Y8.\n"), &laser());
    assert_eq!(rules(&r), ["lead-out-in-part"], "{:?}", r.issues);
    let plain = Config {
        offset_path: false,
        ..laser()
    };
    assert_eq!(rules(&read(&program(OUTLINE), &plain)), ["no-kerf-offset"]);
}

/// Lines of an engraving in the part, with S0 past their ends.
const ENGRAVING: &str =
    "G0 X4. Y5.\nM4\nG1 X5. S0 F3000.\nX15. S100\nX16. S0\nY6.\nX15.\nX5. S150\nX4. S0\nM5\n";

#[test]
fn a_power_under_the_limit_marks_and_does_not_cut() {
    let cfg = marking(500.0);
    let r = read(&program(&format!("{ENGRAVING}{OUTLINE}")), &cfg);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let part = of(&r, Kind::Part);
    assert_eq!((part.len(), part[0].openings), (1, 0));
    assert_eq!(
        r.cuts.iter().map(|c| c.mark).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert_eq!(r.cuts[1].values["power_s_max"], 150.0);
    // Only the cut counts in the length.
    assert_eq!(r.cut_length_mm, r.cuts[2].length_mm);
    // After the outline the part is loose.
    let r = read(&program(&format!("{OUTLINE}{ENGRAVING}")), &cfg);
    assert_eq!(rules(&r), ["cut-after-drop"; 2], "{:?}", r.issues);
    // An engraving alone is a right program, and it cuts no part.
    let r = read(&program(ENGRAVING), &cfg);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(of(&r, Kind::Part).is_empty());
    // Off the sheet it marks nothing.
    let off = ENGRAVING.replace("Y5.", "Y45.").replace("Y6.", "Y46.");
    let r = read(&program(&off), &cfg);
    assert_eq!(rules(&r), ["cuts-nothing"; 2], "{:?}", r.issues);
    // Without the limit each line is a cut, with a warning.
    let r = read(&program(&format!("{ENGRAVING}{OUTLINE}")), &laser());
    assert!(rules(&r).contains(&"open-cut"), "{:?}", r.issues);
}

#[test]
fn an_outline_with_a_side_that_only_marks_lets_no_part_go() {
    // The power falls on one side: over the limit it cuts, under it the part hangs there.
    let text = with("X0.\nY15.\n", "X0. S200\nY15. S800\n");
    let r = read(&text, &marking(100.0));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let low = r.cuts[0].values["power_s_min"];
    assert_eq!((low, r.cuts[0].values["power_s_max"]), (200.0, 800.0));
    let r = read(&text, &marking(500.0));
    assert!(of(&r, Kind::Part).is_empty());
    assert!(rules(&r).contains(&"open-cut"), "{:?}", r.issues);
}

#[test]
fn the_end_and_a_stop_with_the_beam_on() {
    let end = |m: &str, tail: &str| {
        let body = OUTLINE.replace("M4 S800\n", m).replace("M5\n", tail);
        read(program(&body).strip_suffix("M30\n").unwrap(), &laser())
    };
    assert_eq!(rules(&end("", "")), ["head-on-at-end"]);
    assert_eq!(rules(&end("M4\n", "")), ["beam-armed-at-end"]);
    assert_eq!(rules(&end("", "G0 X0.\n")), ["beam-armed-at-end"]);
    // M2 and M30 put it out.
    for m in ["M2\n", "M30\n"] {
        assert_eq!(rules(&end("", m)), NONE, "{m}");
    }
    let r = read(&with("M4 S800\n", "M0\nM4 S800\n"), &laser());
    assert_eq!(rules(&r), ["stop-with-beam-on"], "{:?}", r.issues);
}

#[test]
fn what_grbl_refuses_or_what_is_not_read_never_passes() {
    for (block, rule) in [
        ("M6", "not-on-control"),
        ("G41 D1", "not-on-control"),
        ("G81 X5. Z-1. R1.", "not-on-control"),
        ("G64", "not-on-control"),
        ("M67 E0 Q50", "not-on-control"),
        ("G1 X12. A5.", "axis-not-simulated"),
        ("M3 M4", "block-refused"),
        ("G3 I2. J0.", "block-refused"),
        ("G93\nG1 X12.\nG94 F900.", "block-refused"),
        ("$32=1", "word-format"),
        ("G28", "rapid-with-head-on"),
        ("G92 X0.", "not-interpreted"),
        ("G53 G0 X0.", "not-interpreted"),
        ("G10 L2 P1 X1.", "not-interpreted"),
        ("G18", "not-interpreted"),
        ("#1=2", "macro"),
    ] {
        let r = read(&with("X20.\n", &format!("{block}\nX20.\n")), &laser());
        assert!(
            !r.pass && rules(&r).contains(&rule),
            "{block}: {:?}",
            r.issues
        );
    }
    // A refused block runs nothing: neither its M5 nor its move.
    let r = read(&with("X20.\n", "M5 G1 X40. H1\nX20.\n"), &laser());
    assert_eq!(rules(&r), ["not-on-control"], "{:?}", r.issues);
    assert_eq!(of(&r, Kind::Part).len(), 1);
}

#[test]
fn text_after_the_end_is_an_error() {
    // A second outline below the M30 is never cut.
    let r = read(&format!("{}{OUTLINE}M30\n", program(OUTLINE)), &laser());
    assert_eq!(rules(&r), ["after-end"], "{:?}", r.issues);
    assert!(!r.pass);
    let r = read(&format!("%\n{}%\n", program(OUTLINE)), &laser());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn options_that_do_not_fit_the_control_are_refused() {
    let plasma = Config {
        process: marking(5.0).process,
        ..config()
    };
    for cfg in [plasma, marking(0.0), marking(f64::NAN)] {
        assert!(run(&program(OUTLINE), "t", &cfg).is_err(), "{cfg:?}");
    }
}
