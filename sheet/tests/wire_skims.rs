//! Wire EDM programs (#28): a skim with a wrong coordinate or on the wrong side, a path that runs past
//! a corner, a cut-off after a stop, and a pass that leaves the workpiece.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl. The form of the
//! cut-off is the one of the facts' manual (Mark 21/25, PDF p.70), with our own numbers.

mod wire_common;

use nc2sc_sheet::Report;
use nc2sc_sheet::pieces::Kind;
use wire_common::*;

fn told(r: &Report, rule: &str) -> bool {
    warnings(r).contains(&rule)
}

fn refused(r: &Report) -> bool {
    errors(r).contains(&"skim-order")
}

/// A punch of 20 by 20 mm from its corner, and past that corner at the end.
#[test]
fn a_punch_that_runs_past_its_corner_is_right() {
    for hole in [
        "X-5. Y-5.",
        "X-5. Y0.",
        "X-5. Y-3.",
        "X-2. Y-5.",
        "X0. Y-5.",
    ] {
        for past in ["0.", "-.1", "-.3", "-1.", "-2."] {
            let r = go(&format!(
                "G00 {hole}\nT91\nC001\nG41 H001\nG01 X0. Y0.\nY20.\nX20.\nY0.\nX{past}\nG40 {hole}\n"
            ));
            let all = (errors(&r), warnings(&r));
            assert_eq!(all, (vec![], vec![]), "{hole} {past}: {:?}", r.issues);
            near(pieces(&r, Kind::Part)[0].area_mm2, 400.0, 1.0);
        }
    }
    // The other way round.
    clean(&go(
        "G00 X-5. Y-5.\nT91\nC001\nG42 H001\nG01 X0. Y0.\nX20.\nY20.\nX0.\nY-1.\nG40 X-5. Y-5.\n",
    ));
}

fn cut_off(stop: &str, away: &str) -> Report {
    go(&format!(
        "G00 X10. Y-4.\nT91\nC001\nG42 H001\nG01 X10. Y0.\nX20.\nY20.\nX0.\nY0.\nX7.\nG40 Y-{away}\n{stop}G01 X10.\nY-4.\n"
    ))
}

/// The nib that a cut-off leaves on the part is wanted after a stop, and an error without one.
#[test]
fn a_cut_off_beside_the_edge_after_a_stop_is_a_warning() {
    for away in [".3", ".5", "1.", "2."] {
        let r = cut_off("M00\n", away);
        assert_eq!(errors(&r), Vec::<&str>::new(), "{away}: {:?}", r.issues);
        assert_eq!(warnings(&r), ["not-closed"], "{away}: {:?}", r.issues);
        assert_eq!(pieces(&r, Kind::Part).len(), 1);
        assert_eq!(errors(&cut_off("", away)), ["not-closed"], "{away}");
    }
}

/// Two punches in one threading: the first is cut off after a stop, the second only by its lead.
#[test]
fn a_cut_off_does_not_hide_an_open_contour() {
    let punch = |x: f64, stop: &str| {
        let at = |d: f64| format!("X{:.1}", x + d);
        format!(
            "G01 {} Y-4.\nG42 H001\nG01 {} Y0.\n{}\nY8.\n{}\nY0.\n{}\nG40 Y-.5\n{stop}G01 {}\nY-4.\n",
            at(6.0),
            at(6.0),
            at(8.0),
            at(0.0),
            at(3.0),
            at(6.0)
        )
    };
    for stops in [["M00\n", ""], ["", "M00\n"]] {
        let text = punch(0.0, stops[0]) + &punch(14.0, stops[1]);
        let r = go(&format!("G00 X4. Y-4.\nT91\nC001\n{text}"));
        assert!(
            errors(&r).contains(&"not-closed"),
            "{stops:?}: {:?}",
            r.issues
        );
    }
}

/// An opening, and its skim after a stop.
fn die(skim: &str) -> String {
    opening(0.0, "G41") + "M00\nC002\n" + skim
}

fn skim(side: &str, left: &str) -> String {
    format!("{side} H002\nG01 X5. Y0.\nY5.\nX{left}\nY-5.\nX5.\nY0.\nG40 X0.\n")
}

#[test]
fn a_skim_with_one_wrong_coordinate_is_told() {
    clean(&go(&die(&skim("G41", "-5."))));
    for left in ["-5.1", "-5.3", "-5.5", "-6.", "-7.", "-10."] {
        let r = go(&die(&skim("G41", left)));
        assert!(refused(&r), "{left}: {:?}", r.issues);
        // With a new wire.
        let new = die(&skim("G41", left)).replace("M00\n", "T90\nM00\nT91\n");
        let r = go(&new);
        assert!(refused(&r), "{left}: {:?}", r.issues);
    }
}

/// A punch on a tab from Y8 to Y10, with a skim to `x` and `y`, and the tab after a stop.
fn on_tab(x: &str, y: &str) -> Report {
    go(&format!(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY8.\nG40 X-5.\n\
         C002\nG42 H002\nG01 X0. Y8.\nY0.\nX{x}\nY{y}\nX0.\nY10.\nG40 X-5.\n\
         M00\nC001\nG42 H001\nG01 X0. Y11.\nY7.\nG40 X-5.\n"
    ))
}

#[test]
fn a_skim_of_a_punch_with_a_wrong_coordinate_is_told() {
    let r = on_tab("20.", "20.");
    assert!(!refused(&r), "{:?}", r.issues);
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    for (x, y) in [
        ("19.", "20."),
        ("19.9", "20."),
        ("20.", "19."),
        ("19.", "19."),
    ] {
        let r = on_tab(x, y);
        assert!(refused(&r), "{x} {y}: {:?}", r.issues);
    }
}

/// Arcs are chords, and each offset gives them other points.
#[test]
fn a_skim_of_arcs_is_no_other_contour() {
    for r in [1.0_f64, 3.0, 8.0, 15.0] {
        let pass = |c: &str, h: &str| {
            format!(
                "{c}\nG41 {h}\nG01 X{r:.1} Y0.\nG03 X-{r:.1} Y0. I-{r:.1} J0.\nX{r:.1} Y0. I{r:.1} J0.\nG40 G01 X0.\n"
            )
        };
        let text = format!(
            "G00 X0. Y0.\nT91\n{}M00\n{}{}",
            pass("C001", "H001"),
            pass("C002", "H002"),
            pass("C003", "H003")
        );
        clean(&go(&text));
    }
}

/// The slug is out, so only the programmed edge says on which side the wire belongs.
#[test]
fn a_skim_on_the_wrong_side_is_an_error() {
    let r = go(&die(&skim("G42", "-5.")));
    assert!(errors(&r).contains(&"kerf-wrong-side"), "{:?}", r.issues);
    // A skim in reverse with the side changed is right.
    let back = "G42 H002\nG01 X5. Y0.\nY-5.\nX-5.\nY5.\nX5.\nY0.\nG40 X0.\n";
    clean(&go(&die(back)));
    let r = go(&die(&back.replace("G42", "G41")));
    assert!(errors(&r).contains(&"kerf-wrong-side"), "{:?}", r.issues);
}

/// G91 was left on: the second pass goes from its hole out over the edge.
#[test]
fn a_pass_that_leaves_the_workpiece_is_told() {
    let pass = "G41 H001\nG01 X25. Y0.\nY5.\nX15.\nY-5.\nX25.\nY0.\nG40 X20.\n";
    for hole in ["20.", "0.", "10."] {
        let r = go(&format!(
            "{}T90\nG91\nG00 X{hole}\nT91\n{pass}",
            opening(0.0, "G41") + "M00\n"
        ));
        let found = told(&r, "open-cut") || !errors(&r).is_empty();
        assert!(found, "{hole}: {:?}", r.issues);
    }
}

/// What a pass is told for does not depend on the pass after it.
#[test]
fn a_lead_from_an_inside_corner_is_told_in_one_way() {
    let pass = |h: &str| format!("G41 {h}\nG01 X5. Y5.\nX-5.\nY-5.\nX5.\nY5.\nG40 X0. Y0.\n");
    let one = format!("G00 X0. Y0.\nT91\nC001\n{}", pass("H001"));
    clean(&go(&one));
    let reverse = "G42 H002\nG01 X5. Y5.\nY-5.\nX-5.\nY5.\nX5.\nG40 X0. Y0.\n";
    for skim in [&pass("H002"), reverse] {
        clean(&go(&format!("{one}M00\nC002\n{skim}")));
    }
}
