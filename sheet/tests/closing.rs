//! A path that nearly closes between its leads, and how exact an arc is in a fine grid (#121).
//! Provenance: our own programs; the first two and the disc are from the issue.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report};

fn moved() -> Config {
    Config {
        offset_path: true,
        ..config()
    }
}

fn check(cuts: &[String]) -> Report {
    go_with(cuts, &moved()).report
}

/// An outline of 40 by 30 mm whose last side stops at X18, 2 mm before its start.
const SIDES: &str = "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX18.";

#[test]
fn a_lead_out_does_not_hide_a_path_that_does_not_close() {
    for lead in ["", "\nX10. Y40.", "\nY40.", "\nG3 X8. Y40. I-10. J0."] {
        let r = check(&[cut("X20. Y40.", &format!("{SIDES}{lead}"))]);
        assert_eq!(rules(&r), ["not-closed"], "{lead}: {:?}", r.issues);
        assert!(!r.pass && of(&r, Kind::Part).is_empty());
        let text = &r.issues[0].text;
        assert!(text.contains("2.000 mm"), "{text}");
    }
    // A cut of its own takes the bridge away, before or after: the piece comes out.
    let rest = cut("X19. Y36.", "G1 Y24. F1000.");
    let sides = cut("X20. Y40.", &format!("{SIDES}\nX10. Y40."));
    for cuts in [[rest.clone(), sides.clone()], [sides, rest]] {
        let r = check(&cuts);
        assert!(!rules(&r).contains(&"not-closed"), "{:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn leads_near_each_other_and_slots_on_purpose_are_no_errors() {
    // The leads of a closed outline end 2 mm from each other.
    let r = check(&[cut(
        "X20. Y40.",
        "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX20.\nX22. Y40.",
    )]);
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    for (name, at, blocks) in [
        (
            "a U",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX60.\nY3.\nX0.\nX-9. Y12.",
        ),
        (
            "a zigzag",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX60.\nY3.\nX0.\nY6.\nX60.\nY9.\nX0.\nX-9. Y18.",
        ),
        (
            "a side left open",
            "X-9. Y-9.",
            "G1 X0. Y0. F1000.\nX60.\nY40.\nX0.\nX-9. Y49.",
        ),
        // Half circles, each 3 mm further out than the one a turn before it.
        (
            "a spiral",
            "X25. Y0.",
            "G1 X40. F1000.\nG3 X9.5 Y0. I-15.25 J0.\nX43. I16.75\nX6.5 I-18.25\nX46. I19.75\nX3.5 I-21.25\nG1 X-9.",
        ),
    ] {
        let r = check(&[cut(at, blocks)]);
        assert_eq!(rules(&r), ["open-cut"], "{name}: {:?}", r.issues);
        assert!(r.pass);
    }
}

/// `docs/sheet.md`: an edge is placed to within a twentieth of the grid step, an arc too.
#[test]
fn an_arc_is_as_exact_as_a_line_at_each_kerf() {
    for kerf in [0.1, 0.2, 0.4, 1.0, 1.5] {
        for radius in [2.0, 5.0] {
            let cfg = Config {
                sheet: None,
                kerf: Some(kerf),
                resolution: None,
                ..moved()
            };
            let circle = cut(
                &format!("X{} Y0.", radius + 1.0),
                &format!("G1 X{radius:.1} F500.\nG3 I-{radius:.1} J0."),
            );
            let r = go_with(&[circle], &cfg).report;
            let part = of(&r, Kind::Part)[0];
            let promised = r.resolution_mm / 20.0;
            let exact = radius - kerf / 2.0;
            for p in &part.outer {
                let off = (p[0].hypot(p[1]) - exact).abs();
                assert!(off <= promised, "kerf {kerf}, R{radius}: {off} at {p:?}");
            }
            for side in part.box_mm.iter().flatten() {
                let off = (side.abs() - exact).abs();
                assert!(
                    off <= promised,
                    "kerf {kerf}, R{radius}: {off}, not {promised}"
                );
            }
        }
    }
}
