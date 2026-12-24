//! Contours that tabs hold in the sheet (#25, #26): the pierce, the leads, the kerf and the holes in
//! them are checked as for a contour that closes. And the height of a waterjet nozzle.
//! Provenance: our own programs.

mod common;

use common::*;
use gcode_sim::issue::Severity;
use nc2sc_sheet::codes::Jet;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report, run};

const NONE: [&str; 0] = [];

fn jet() -> Config {
    Config {
        control: "waterjet-iso".into(),
        sheet: Some(Sheet {
            min: [-10.0, -10.0],
            max: [30.0, 30.0],
        }),
        resolution: Some(0.2),
        offset_path: true,
        process: ProcessOptions {
            jet: Jet {
                water: Some([10, 11]),
                abrasive: Some([12, 13]),
            },
            tabs: Some(2.0),
            ..ProcessOptions::default()
        },
        ..config()
    }
}

fn read(body: &str, cfg: &Config) -> Report {
    let text = format!("G21 G90 G94 G17 G40\n{body}M30\n");
    run(&text, "held.nc", cfg).unwrap().report
}

/// A cut from the pierce `at`.
fn water(at: &str, path: &str) -> String {
    format!("G0 {at}\nM10\nG4 P0.3\nM12\nG4 P0.8\nG1 F300\n{path}M13\nM11\n")
}

/// 20 by 15 mm from the middle of the upper side, 3 mm short of its start: 2 mm of metal.
const HELD: &str = "Y15.\nX20.\nY0.\nX0.\nY15.\nX7.\n";
const HOLE: &str = "X12.\nG3 X12. Y7. I-2. J0.\n";

fn has_tab(r: &Report) -> bool {
    r.issues.iter().any(|i| i.rule == "tab")
}

#[test]
fn a_tab_is_seen_behind_a_lead_out() {
    for out in ["", "Y20.\n", "X4. Y18.\n", "G2 X6. Y16. I0. J1.\n"] {
        let r = read(&water("X10. Y20.", &format!("{HELD}{out}")), &jet());
        assert_eq!(rules(&r), NONE, "{out}: {:?}", r.issues);
        assert!(has_tab(&r), "{out}");
        let text = &r.issues.iter().find(|i| i.rule == "tab").unwrap().text;
        assert!(text.contains("2.000 mm"), "{out}: {text}");
        assert!(of(&r, Kind::Part).is_empty(), "{out}");
    }
    // A gap wider than the tab is still an error.
    let wide = water("X10. Y20.", &HELD.replace("X7.", "X6.5"));
    let r = read(&wide, &jet());
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
}

#[test]
fn a_lead_out_does_not_hide_a_gap_that_no_tab_allows() {
    // 2.5 mm of metal with tabs of 2 mm, and 2 mm of metal with no `--tabs` (#121).
    let mut plain = jet();
    plain.process.tabs = None;
    let wide = HELD.replace("X7.", "X6.5");
    for (sides, cfg) in [(wide.as_str(), &jet()), (HELD, &plain)] {
        for out in ["", "Y20.\n", "X3. Y20.\n"] {
            let r = read(&water("X10. Y20.", &format!("{sides}{out}")), cfg);
            assert_eq!(rules(&r), ["not-closed"], "{out}: {:?}", r.issues);
            assert!(!r.pass && !has_tab(&r), "{out}");
        }
    }
}

#[test]
fn leads_that_cross_in_front_of_a_tab_are_a_warning() {
    // From behind the start and on past the end, so they meet above the gap.
    let r = read(
        &water("X6. Y19.", &format!("X10. {HELD}X11. Y19.\n")),
        &jet(),
    );
    assert_eq!(rules(&r), ["leads-cross"], "{:?}", r.issues);
    assert!(!has_tab(&r) && of(&r, Kind::Part).len() == 1);
    // On a contour that closes such leads are right.
    let whole = HELD.replace("X7.", "X10.");
    let r = read(
        &water("X6. Y19.", &format!("X10. {whole}X14. Y19.\n")),
        &jet(),
    );
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
}

#[test]
fn a_contour_with_a_tab_gets_the_checks_of_a_closed_one() {
    for (at, rule) in [
        ("X10. Y15.", "pierce-on-edge"),
        ("X10. Y9.", "lead-in-part"),
    ] {
        let r = read(&water(at, HELD), &jet());
        assert_eq!(rules(&r), [rule], "{at}: {:?}", r.issues);
        assert!(!r.pass && has_tab(&r), "{at}");
    }
    let r = read(&water("X10. Y20.", &format!("{HELD}Y9.\n")), &jet());
    assert_eq!(rules(&r), ["lead-out-in-part"], "{:?}", r.issues);
    // No kerf offset, and nobody says that the path has it.
    let cfg = Config {
        offset_path: false,
        ..jet()
    };
    let r = read(&water("X10. Y20.", HELD), &cfg);
    assert_eq!(rules(&r), ["no-kerf-offset"], "{:?}", r.issues);
    // It leaves the sheet.
    let cfg = Config {
        sheet: Some(Sheet {
            min: [-10.0, -10.0],
            max: [15.0, 30.0],
        }),
        ..jet()
    };
    let r = read(&water("X10. Y20.", HELD), &cfg);
    assert!(rules(&r).contains(&"off-sheet"), "{:?}", r.issues);
}

#[test]
fn the_kerf_side_of_a_contour_with_a_tab_is_checked() {
    let mut cfg = config();
    cfg.process.tabs = Some(2.0);
    // Clockwise: G41.1 has the kerf outside, G42.1 on the part.
    for (code, want) in [("G41.1", None), ("G42.1", Some("kerf-wrong-side"))] {
        let body =
            format!("{code} D1.\nG1 Y30. F2000.\nX40.\nY0.\nX0.\nY30.\nX18.\nG40\nG1 X15. Y36.");
        let r = go_with(&[cut("X20. Y36.", &body)], &cfg).report;
        assert_eq!(rules(&r), Vec::from_iter(want), "{code}: {:?}", r.issues);
        assert!(has_tab(&r), "{code}");
    }
}

#[test]
fn a_hole_in_a_part_with_tabs_is_right() {
    let hole = water("X10. Y7.", HOLE);
    let halves = [
        water("X11.5 Y20.", "Y15.\nX20.\nY0.\nX11.5\nY-5.\n"),
        water("X8.5 Y20.", "Y15.\nX0.\nY0.\nX8.5\nY-5.\n"),
    ];
    let halves = halves.concat();
    for (outline, want) in [
        (water("X10. Y20.", HELD), vec![]),
        (halves, vec!["open-cut"; 2]),
    ] {
        let r = read(&format!("{hole}{outline}"), &jet());
        assert_eq!(rules(&r), want, "{:?}", r.issues);
        // What falls out of the hole is no part.
        assert!(of(&r, Kind::Part).is_empty());
        assert_eq!(of(&r, Kind::Scrap).len(), 1);
        // From the part's side of the hole it is an error.
        let wrong = water("X15.5 Y7.", HOLE);
        let r = read(&format!("{wrong}{outline}"), &jet());
        assert!(rules(&r).contains(&"lead-in-part"), "{:?}", r.issues);
    }
    // The slug of a hole held by a tab, in a part that comes out.
    let slug = water("X10. Y7.", "X13.\nG3 X11.9284 Y4.7019 I-3. J0.\n");
    let whole = water("X10. Y20.", &HELD.replace("X7.", "X10."));
    let r = read(&format!("{slug}{whole}"), &jet());
    assert_eq!(rules(&r), NONE, "{:?}", r.issues);
    assert!(has_tab(&r) && of(&r, Kind::Part).len() == 1);
}

#[test]
fn half_a_contour_with_a_tab_gets_the_checks_too() {
    let right = "Y15.\nX20.\nY0.\nX11.5\nY-5.\n";
    let left = water("X8.5 Y20.", "Y15.\nX0.\nY0.\nX8.5\nY-5.\n");
    for (at, rule) in [
        ("X11.5 Y15.", "pierce-on-edge"),
        ("X11.5 Y9.", "lead-in-part"),
    ] {
        let r = read(&format!("{}{left}", water(at, right)), &jet());
        assert_eq!(rules(&r), [rule, "open-cut", "open-cut"], "{:?}", r.issues);
    }
}

#[test]
fn a_notch_does_not_hide_a_side_that_was_forgotten() {
    // The mouth of an undercut notch is as wide as a gap with a tab, and the notch is most of the
    // cut: the rest of the outline is missing.
    let notch = "X19.\nY15.\nX11.5\nX15. Y5.\nX5.\nX8.5 Y15.\nX2.\nY20.\n";
    let r = read(&water("X19. Y20.", notch), &jet());
    assert!(!has_tab(&r), "{:?}", r.issues);
    assert!(rules(&r).contains(&"open-cut"), "{:?}", r.issues);
}

#[test]
fn the_height_of_the_nozzle_is_looked_at() {
    let whole = HELD.replace("X7.", "X10.");
    let at = |z: &str, path: &str| read(&format!("G0 {z}\n{}", water("X10. Y20.", path)), &jet());
    assert_eq!(rules(&at("Z3.", &whole)), NONE);
    // Below zero: before the water is on, and later. Once, and no error: Z0 can be elsewhere.
    for (z, first) in [("Z-5.", ""), ("Z3.", "Z-5.\n"), ("Z-5.", "Z-6.\n")] {
        let r = at(z, &format!("{first}{whole}"));
        assert_eq!(rules(&r), ["head-in-sheet"], "{z} {first}: {:?}", r.issues);
        assert_eq!(r.issues[0].severity, Severity::Warning);
    }
    // A feed in Z only between two sides; before the first move it is a part of the pierce.
    let r = at("Z3.", &whole.replace("X20.\n", "X20.\nZ5. F5\nF300\n"));
    assert_eq!(rules(&r), ["z-feed-with-water-on"], "{:?}", r.issues);
    assert_eq!(rules(&at("Z5.", &format!("Z3.\n{whole}"))), NONE);
}

#[test]
fn a_laser_dwell_with_s0_pierces_nothing() {
    let cfg = Config {
        control: "grbl-laser".into(),
        kerf: Some(0.2),
        resolution: None,
        process: ProcessOptions::default(),
        ..jet()
    };
    let body = |s: &str, after: &str| {
        format!(
            "G0 X10. Y18.\nG1 F900\nM3 {s}\nG4 P0.4\n{after}S800\nG1 Y15.\nX20.\nY0.\nX0.\nY15.\nX10.\nM5\n"
        )
    };
    let r = read(&body("S0", ""), &cfg);
    assert_eq!(rules(&r), ["dwell-with-beam-off"], "{:?}", r.issues);
    assert_eq!(rules(&read(&body("S800", ""), &cfg)), NONE);
    // The head goes on to another place first: no pierce was meant there.
    assert_eq!(rules(&read(&body("S0", "G0 X10. Y17.\nG1\n"), &cfg)), NONE);
}
