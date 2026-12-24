//! Wire EDM programs (#28): a skim with a wrong coordinate on the side where nothing stays, and
//! openings that begin in a sharp tip.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::Report;
use wire_common::*;

fn told(r: &Report) -> bool {
    errors(r).contains(&"skim-order")
}

/// An opening of 10 by 10 mm, and what comes after its stop.
fn die(skim: &str) -> String {
    opening(0.0, "G41") + "M00\nC002\n" + skim
}

/// The skim with the X of its first line, and the corners after it.
fn skim(x: &str, [top, left, bottom, right]: [&str; 4]) -> String {
    format!("G41 H002\nG01 X{x} Y0.\nY{top}\nX{left}\nY{bottom}\nX{right}\nY0.\nG40 X0.\n")
}

fn check(skim: &str, wrong: bool) {
    let same = die(skim);
    for text in [same.replace("M00\n", "T90\nM00\nT91\n"), same] {
        let r = go(&text);
        assert_eq!(told(&r), wrong, "{skim}: {:?}", r.issues);
        if !wrong {
            clean(&r);
        }
    }
}

#[test]
fn a_skim_that_misses_an_edge_is_told() {
    check(&skim("5.", ["5.", "-5.", "-5.", "5."]), false);
    for v in ["4.95", "4.9", "4.5", "4.", "3.", "2.", "1."] {
        let minus = format!("-{v}");
        check(&skim("5.", ["5.", &minus, "-5.", "5."]), true);
        check(&skim("5.", [v, "-5.", "-5.", "5."]), true);
        check(&skim("5.", ["5.", "-5.", &minus, "5."]), true);
        // Only the first line or only the last one is wrong: beside a lead.
        check(&skim(v, ["5.", "-5.", "-5.", "5."]), true);
        check(&skim("5.", ["5.", "-5.", "-5.", v]), true);
        // Each edge is wrong, and the pass goes through air.
        if v != "4.95" {
            check(&skim(v, [v, &minus, &minus, v]), true);
        }
    }
    // On the far side of the middle.
    check(&skim("5.", ["5.", "2.", "-5.", "5."]), true);
}

#[test]
fn a_skim_in_reverse_that_misses_an_edge_is_told() {
    let back =
        |left: &str| format!("G42 H002\nG01 X5. Y0.\nY-5.\nX{left}\nY5.\nX5.\nY0.\nG40 X0.\n");
    check(&back("-5."), false);
    for left in ["-4.9", "-4.", "-2."] {
        check(&back(left), true);
    }
}

#[test]
fn a_skim_may_begin_on_another_edge_and_split_a_line() {
    for text in [
        "G41 H002\nG01 X0. Y5.\nX-5.\nY-5.\nX5.\nY5.\nX0.\nG40 Y0.\n",
        "G41 H002\nG01 X5. Y0.\nY2.\nY5.\nX1.\nX-5.\nY-5.\nX5.\nY0.\nG40 X0.\n",
    ] {
        check(text, false);
    }
}

/// Right or wrong, the program does not say.
#[test]
fn a_skim_with_another_lead_under_the_offset_is_refused() {
    let two = "G41 H002\nG01 X3. Y0.\nX5.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nG40 X0.\n";
    check(two, true);
}

/// A punch on a tab from Y8 to Y10, a skim with its right edge at `x`, and the tab after a stop.
fn on_tab(x: &str) -> Report {
    go(&format!(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY8.\nG40 X-5.\n\
         C002\nG42 H002\nG01 X0. Y8.\nY0.\nX{x}\nY20.\nX0.\nY10.\nG40 X-5.\n\
         M00\nC001\nG42 H001\nG01 X0. Y11.\nY7.\nG40 X-5.\n"
    ))
}

#[test]
fn a_skim_of_a_punch_that_misses_an_edge_is_told() {
    let r = on_tab("20.");
    assert!(!told(&r) && errors(&r).is_empty(), "{:?}", r.issues);
    for x in ["20.05", "20.1", "20.2", "20.35", "20.4", "21."] {
        let r = on_tab(x);
        assert!(told(&r), "{x}: {:?}", r.issues);
    }
}

/// A die with a tip of `angle` degrees at X8 Y0, where the pass begins and ends.
fn tip(angle: f64, h: &str) -> String {
    let y = 10.0 * (angle / 2.0).to_radians().tan();
    format!("G41 {h}\nG01 X8. Y0.\nX-2. Y{y:.4}\nX-6.\nY-{y:.4}\nX-2.\nX8. Y0.\nG40 X0. Y0.\n")
}

/// The kerf goes past the first edge at the end: the report says so, with a skim and without one.
#[test]
fn a_contour_that_begins_in_an_inside_corner_has_a_note() {
    let noted = |r: &Report| {
        let mut all = r.issues.iter().filter(|i| i.rule == "lead-out-in-part");
        all.any(|i| {
            i.text
                .starts_with("pass 1 begins and ends in an inside corner")
        })
    };
    for angle in [20.0, 60.0, 90.0, 120.0] {
        let one = format!("G00 X0. Y0.\nT91\nC001\n{}", tip(angle, "H001"));
        assert!(noted(&go(&one)), "{angle}");
        let two = format!("{one}M00\nC002\n{}", tip(angle, "H002"));
        assert!(noted(&go(&two)), "{angle}");
    }
    for right in [die(""), punch()] {
        assert!(!noted(&go(&right)), "{right}");
    }
}

/// A lead that goes wrong beside a sharp tip is no part of the tip.
#[test]
fn a_wrong_lead_out_of_a_sharp_tip_is_told() {
    for angle in [30.0, 40.0, 60.0, 90.0] {
        // Past the tip and back, and through the upper wall and back.
        for wrong in ["X9.5 Y0.", "X5. Y5.", "X7. Y3."] {
            let one = tip(angle, "H001").replace("G40 X0. Y0.", &format!("G40 {wrong}\nX0. Y0."));
            for text in [
                one.clone(),
                format!("{one}M00\nC002\n{}", tip(angle, "H002")),
            ] {
                let r = go(&format!("G00 X0. Y0.\nT91\nC001\n{text}"));
                let found = errors(&r).contains(&"lead-out-in-part");
                assert!(found, "{angle} {wrong}: {:?}", r.issues);
            }
        }
    }
}

/// Nothing comes after the lead-out, and a skim changes nothing for the pass before it.
#[test]
fn a_die_that_begins_in_a_sharp_tip_is_right() {
    for angle in [20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 75.0, 90.0, 120.0] {
        let one = format!("G00 X0. Y0.\nT91\nC001\n{}", tip(angle, "H001"));
        for text in [
            one.clone(),
            format!("{one}M00\nC002\n{}", tip(angle, "H002")),
        ] {
            let r = go(&text);
            let all = (errors(&r), warnings(&r));
            assert_eq!(all, (vec![], vec![]), "{angle}: {:?}\n{text}", r.issues);
        }
    }
}
