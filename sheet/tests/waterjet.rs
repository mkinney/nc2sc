//! Waterjet programs (#26): the stated codes, the abrasive, and tabs.
//! Provenance: our own programs, and CamCraft output (tests/fixtures/PROVENANCE.md).

mod common;

use common::*;
use nc2sc_sheet::codes::Jet;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::{ProcessOptions, code_pair};
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

fn jet(water: Option<[u16; 2]>, abrasive: Option<[u16; 2]>) -> Config {
    Config {
        control: "waterjet-iso".into(),
        sheet: Some(Sheet {
            min: [-10.0, -10.0],
            max: [30.0, 30.0],
        }),
        resolution: Some(0.2),
        offset_path: true,
        process: ProcessOptions {
            jet: Jet { water, abrasive },
            ..ProcessOptions::default()
        },
        ..config()
    }
}

fn abrasive() -> Config {
    jet(Some([10, 11]), Some([12, 13]))
}

fn read(text: &str, cfg: &Config) -> Report {
    run(text, "jet.nc", cfg).unwrap().report
}

/// A part of 19 by 14 mm (a kerf of 1 mm on a path of 20 by 15), from a pierce outside of it.
const OUTLINE: &str = "G0 X10. Y20.\nM10\nG4 P0.3\nM12\nG4 P0.8\nG1 Y15. F300.\nX20.\nY0.\nX0.\nY15.\nX10.\nY18.\nM13\nM11\n";

fn program(body: &str) -> String {
    format!("G21 G90 G94 G17 G40\nG54\n{body}M30\n")
}

fn with(old: &str, new: &str) -> String {
    assert!(OUTLINE.contains(old), "{old}");
    program(&OUTLINE.replacen(old, new, 1))
}

/// No page of this control says that a `;` starts a comment (#204).
#[test]
fn words_after_a_semicolon_are_a_warning() {
    let found = |text: &str| -> Vec<usize> {
        let r = read(text, &abrasive());
        let own = r.issues.into_iter().filter(|i| i.rule == "second-block");
        own.map(|i| i.line).collect()
    };
    let line = |new: &str| with("X20.\n", &format!("{new}\n"));
    assert_eq!(found(&line("X20. ; G0 X5.")), [9]);
    for right in ["X20. ;", "X20. ; (G0 X5.)", "X20. ; right side"] {
        assert_eq!(found(&line(right)).len(), 0, "{right}");
    }
    let whole = program(OUTLINE);
    let last = whole.lines().count() + 1;
    assert_eq!(found(&format!("{whole}; G0 X5.\n")), [last]);
}

#[test]
fn camcraft_plates_come_out_in_size() {
    // The same plate with other M codes, and with chords for its arcs.
    for (name, codes, dwells) in [
        ("plate.nc", [[10, 11], [12, 13]], [0.3, 0.8]),
        ("plate_inch_chords.nc", [[64, 65], [66, 67]], [300.0, 800.0]),
    ] {
        let path = format!(
            "{}/../tests/fixtures/waterjet/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let cfg = Config {
            sheet: None,
            resolution: None,
            ..jet(Some(codes[0]), Some(codes[1]))
        };
        let r = read(&std::fs::read_to_string(path).unwrap(), &cfg);
        assert_eq!(rules(&r), NONE, "{name}: {:?}", r.issues);
        assert_eq!(r.process, "waterjet");
        let part = of(&r, Kind::Part)[0];
        let [w, h] = size(part);
        assert!((w - 100.0).abs() < 0.02 && (h - 60.0).abs() < 0.02);
        // The hole is 20 mm across.
        assert!((part.area_mm2 - 5685.8).abs() < 1.0, "{}", part.area_mm2);
        let v = &r.cuts[0].values;
        assert_eq!([v["valve_dwell_p"], v["pierce_dwell_p"]], dwells);
    }
}

#[test]
fn the_codes_of_the_valves_are_the_users() {
    let refused = [
        jet(None, None),
        jet(None, Some([12, 13])),
        // A code of the standard, and one code for two things.
        jet(Some([3, 5]), None),
        jet(Some([10, 10]), None),
        jet(Some([10, 11]), Some([11, 12])),
        Config {
            control: "tormach-plasma".into(),
            ..abrasive()
        },
    ];
    for cfg in refused {
        assert!(run(&program(OUTLINE), "t", &cfg).is_err(), "{cfg:?}");
    }
    assert_eq!(code_pair("--water", "M10, m11"), Ok([10, 11]));
    for bad in ["M10", "10,11,12", "10,x", "-1,2", "1000,2", ""] {
        assert!(code_pair("--water", bad).is_err(), "{bad}");
    }
    // Other numbers than the program's: nothing is cut, and it does not pass.
    let r = read(&program(OUTLINE), &jet(Some([20, 21]), Some([22, 23])));
    assert!(rules(&r).contains(&"no-cut") && rules(&r).contains(&"not-interpreted"));
}

#[test]
fn a_cut_with_no_abrasive_is_an_error() {
    for (old, new) in [("M12\n", ""), ("X0.\n", "M13\nX0.\n")] {
        let r = read(&with(old, new), &abrasive());
        assert_eq!(rules(&r), ["cut-with-no-abrasive"], "{:?}", r.issues);
        assert!(!r.pass);
    }
    // A job with water only.
    let water = with("M12\nG4 P0.8\n", "").replace("M13\n", "");
    let r = read(&water, &jet(Some([10, 11]), None));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert_eq!(r.cuts[0].values["pierce_dwell_p"], 0.3);
}

#[test]
fn the_abrasive_flows_only_with_the_water() {
    for (old, new) in [
        ("M10\nG4 P0.3\nM12\n", "M12\nM10\n"),
        ("M13\nM11\n", "M11\nM13\n"),
    ] {
        let r = read(&with(old, new), &abrasive());
        assert_eq!(rules(&r), ["abrasive-without-water"], "{:?}", r.issues);
    }
    // Two valves in one block: no document gives their order.
    let r = read(&with("M10\nG4 P0.3\nM12\n", "M10 M12\n"), &abrasive());
    assert!(rules(&r).contains(&"order-not-known"), "{:?}", r.issues);
}

#[test]
fn a_valve_beside_a_move_or_a_dwell_has_no_known_order() {
    // The abrasive on beside the lead-in, off beside the lead-out, and beside a rapid.
    for (old, new) in [
        ("M12\nG4 P0.8\nG1 Y15. F300.\n", "G1 Y15. F300. M12\n"),
        ("Y18.\nM13\n", "Y18. M13\n"),
        ("G0 X10. Y20.\n", "G0 X10. Y20. M13\n"),
    ] {
        let r = read(&with(old, new), &abrasive());
        assert_eq!(rules(&r), ["order-not-known"], "{new}: {:?}", r.issues);
        assert!(!r.pass, "{new}");
    }
    // The moves after that block are judged as before.
    let r = read(&with("X0.\n", "X0. M13\n"), &abrasive());
    assert_eq!(rules(&r), ["order-not-known", "cut-with-no-abrasive"]);
    // Beside a dwell only the time of the pierce is in doubt.
    let r = read(&with("M12\nG4 P0.8\n", "M12 G4 P0.8\n"), &abrasive());
    assert_eq!(rules(&r), ["order-not-known"], "{:?}", r.issues);
    assert!(r.pass && !r.cuts[0].values.contains_key("pierce_dwell_p"));
}

#[test]
fn a_stop_with_the_water_on_is_a_warning() {
    for m in ["M0", "M1"] {
        let r = read(&with("M13\n", &format!("{m}\nM13\n")), &abrasive());
        assert_eq!(rules(&r), ["stop-with-water-on"], "{:?}", r.issues);
        // With the water off, also by the same block, it is right.
        for new in [format!("M11\n{m}\n"), format!("M11 {m}\n")] {
            let r = read(&with("M11\n", &new), &abrasive());
            assert!(!rules(&r).contains(&"stop-with-water-on"), "{new}");
        }
    }
}

#[test]
fn a_tool_change_with_the_water_on_is_a_warning() {
    let r = read(&with("X0.\n", "X0.\nM6\n"), &abrasive());
    assert_eq!(rules(&r), ["stop-with-water-on"], "{:?}", r.issues);
    let r = read(&with("G0 X10. Y20.\n", "M6\nG0 X10. Y20.\n"), &abrasive());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn inverse_time_needs_a_feed_in_each_feed_move() {
    // One F for the whole outline is right in G94 only (NIST p.37).
    let text = program(OUTLINE).replace("G94", "G93");
    let r = read(&text, &abrasive());
    assert_eq!(rules(&r), ["inverse-time"; 6], "{:?}", r.issues);
    assert!(!r.pass);
    // With an F in each one, and with the rapids left alone, it is right.
    let mut each = String::new();
    let mut feeds = false;
    for l in text.lines() {
        feeds = (feeds || l.starts_with("G1")) && !l.starts_with('M');
        let f = if feeds && !l.contains('F') {
            " F20."
        } else {
            ""
        };
        each += &format!("{l}{f}\n");
    }
    let r = read(&each, &abrasive());
    assert_eq!(rules(&r), NONE, "{each}: {:?}", r.issues);
    let r = read(&text.replace("G1 Y15.", "G94 G1 Y15."), &abrasive());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn a_dwell_in_a_cut_is_a_warning() {
    let r = read(&with("X20.\n", "X20.\nG4 P5\n"), &abrasive());
    assert_eq!(rules(&r), ["dwell-with-water-on"], "{:?}", r.issues);
    // After the abrasive is off, the water clears the nozzle.
    let r = read(&with("M13\n", "M13\nG4 P0.5\n"), &abrasive());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn a_cut_from_hole_to_hole_is_a_warning() {
    let holes = "G0 X5. Y7.\nM10\nM12\nG1 X7. F300.\nG3 X7. Y7. I-2. J0.\nG1 X16.\nG3 X16. Y7. I-2. J0.\nM13\nM11\n";
    let r = read(&program(&format!("{holes}{OUTLINE}")), &abrasive());
    assert_eq!(rules(&r), ["cut-through-part"], "{:?}", r.issues);
}

#[test]
fn the_checks_of_plasma_hold_for_the_waterjet() {
    let cfg = abrasive();
    assert_eq!(rules(&read(&program(OUTLINE), &cfg)), NONE);
    let hole = "G0 X8. Y7.\nM10\nM12\nG1 X10. F300.\nG3 X10. Y7. I-2. J0.\nM13\nM11\n";
    let r = read(&program(&format!("{hole}{OUTLINE}")), &cfg);
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    let r = read(&program(&format!("{OUTLINE}{hole}")), &cfg);
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    for (old, new, rule) in [
        ("G0 X10. Y20.", "G0 X10. Y10.", "lead-in-part"),
        ("Y18.\n", "Y8.\n", "lead-out-in-part"),
        ("M13\nM11\n", "", "head-on-at-end"),
        ("M13\nM11\n", "G0 X0.\nM13\nM11\n", "rapid-with-head-on"),
        ("M10\n", "", "no-cut"),
    ] {
        let r = read(&with(old, new), &cfg);
        assert!(
            !r.pass && rules(&r).contains(&rule),
            "{new}: {:?}",
            r.issues
        );
    }
    // G41 on a clockwise outline puts the kerf outside, G42 on the part.
    for (code, want) in [("G41", None), ("G42", Some("kerf-wrong-side"))] {
        let text = with("G1 Y15.", &format!("{code} D1\nG1 Y15.")).replace("Y18.", "G40\nY18.");
        let r = read(&text, &cfg);
        assert_eq!(rules(&r).contains(&"kerf-wrong-side"), want.is_some());
        // The width is in the control's table, which the program does not show.
        assert!(rules(&r).contains(&"kerf-from-table"), "{:?}", r.issues);
    }
}

#[test]
fn what_the_standard_does_not_have_never_passes() {
    for (block, rule) in [
        ("G41.1 D1.", "not-interpreted"),
        ("G91.1", "not-interpreted"),
        ("M50", "not-interpreted"),
        ("M14", "not-interpreted"),
        ("G4 X0.8", "missing-word"),
        ("G3 I2. J0.", "arc"),
        ("G3 X12. Y15. I1.004 J0.", "arc-radius"),
    ] {
        let r = read(&with("X20.\n", &format!("{block}\nG1 X20.\n")), &abrasive());
        assert!(
            !r.pass && rules(&r).contains(&rule),
            "{block}: {:?}",
            r.issues
        );
    }
}

#[test]
fn a_tab_within_the_stated_width_is_no_error() {
    // The path stops 1.5 mm before its start: with the kerf of 1 mm, 0.5 mm of metal is left.
    let text = "G0 X10. Y20.\nM10\nM12\nG1 Y15. F300.\nX20.\nY0.\nX0.\nY15.\nX8.5\nM13\nM11\n";
    let tabs = |w: Option<f64>| {
        let mut cfg = abrasive();
        cfg.process.tabs = w;
        read(&program(text), &cfg)
    };
    for w in [None, Some(0.4)] {
        assert_eq!(rules(&tabs(w)), ["not-closed"], "{w:?}");
    }
    let r = tabs(Some(0.6));
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(r.issues.iter().any(|i| i.rule == "tab"));
    // The piece is still in the sheet.
    assert!(of(&r, Kind::Part).is_empty());
    let mut cfg = abrasive();
    cfg.process.tabs = Some(-1.0);
    assert!(run(&program(text), "t", &cfg).is_err());
}
