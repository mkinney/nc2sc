//! Wire EDM programs (#28): the wire is threaded a second time, in the same opening or by hand in
//! the next one.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::Report;
use nc2sc_sheet::pieces::Kind;
use wire_common::*;

/// The opening round X`x` Y0 whose path goes `past` mm on after it closed: a wedge is left between
/// its leads.
fn over(x: f64, past: f64) -> String {
    let end = format!("Y{past:.1}\nG40 X{x:.1} Y0.\n");
    let die = opening(x, "G41").replace(&format!("Y0.\nG40 X{x}.\n"), &end);
    assert!(die.contains(&end));
    die
}

fn skim(x: f64) -> String {
    opening(x, "G41")
        .replace("C001", "C002")
        .replace("H001", "H002")
}

/// Every loose piece is waste, and nothing is told.
fn only_waste(r: &Report, openings: usize) {
    clean(r);
    assert!(pieces(r, Kind::Part).is_empty());
    assert!(pieces(r, Kind::Scrap).len() >= openings);
    assert_eq!(pieces(r, Kind::Sheet)[0].openings, openings);
}

#[test]
fn the_wedge_of_an_overcut_is_waste_after_a_new_thread_too() {
    for past in [0.5, 1.0, 1.5, 2.0, 3.0] {
        let r = go(&format!("{}T90\nM00\n{}", over(0.0, past), skim(0.0)));
        only_waste(&r, 1);
    }
    // Two dies are cut first and skimmed after.
    let (a, b) = (over(0.0, 2.0), over(20.0, 2.0));
    let r = go(&format!(
        "{a}T90\nM00\n{b}T90\nM00\n{}T90\n{}",
        skim(0.0),
        skim(20.0)
    ));
    only_waste(&r, 2);
}

/// The slug hangs on a tab of 2 mm, and a new wire cuts it with an overcut.
#[test]
fn the_wedge_of_a_tab_that_is_cut_last_is_waste() {
    let rough = opening(0.0, "G41").replace("\nY0.\nG40 X0.", "\nY-2.\nG40 X0. Y0.");
    let tab = "T90\nM00\nT91\nG41 H001\nG01 X5. Y-2.\nY2.\nG40 X0. Y0.\n";
    let r = go(&format!("{rough}{tab}T90\nM00\n{}", skim(0.0)));
    only_waste(&r, 1);
}

/// A machine with no wire threader: the operator cuts and threads the wire at the stops.
#[test]
fn a_second_start_hole_with_the_wire_threaded_by_hand() {
    let (a, b) = (opening(0.0, "G41"), opening(20.0, "G41"));
    let (a, b) = (
        a.replace("G00 X0. Y0.\nT91\n", "G92 X0. Y0.\n"),
        b.replace("T91\n", ""),
    );
    let b = b.strip_prefix("G00 X20. Y0.\n").unwrap();
    let two = |before: &str, after: &str| go(&format!("{a}{before}G00 X20. Y0.\n{after}{b}"));
    let r = two("M00\n", "M00\n");
    clean(&r);
    assert_eq!(pieces(&r, Kind::Scrap).len(), 2);
    let hole = r.issues.iter().find(|i| i.rule == "start-hole").unwrap();
    assert!(hole.text.contains("X20.000 Y0.000"), "{}", hole.text);
    // The wire was not cut before the rapid, or it is threaded before it.
    for (before, after) in [("", "M00\n"), ("M00\n", ""), ("", "")] {
        let r = two(before, after);
        assert!(
            errors(&r).contains(&"rapid-with-wire"),
            "{before}{after}: {:?}",
            r.issues
        );
    }
    // A setting can switch one of the two stops off.
    for (before, after) in [("M01\n", "M00\n"), ("M00\n", "M01\n"), ("M01\n", "T91\n")] {
        let r = two(before, after);
        assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
        assert!(warnings(&r).contains(&"rapid-with-wire"), "{:?}", r.issues);
    }
    // The same wire goes on after the stop, with no rapid or in the open place.
    for go_on in ["", "G00 X-2. Y0.\nX0.\n"] {
        let more = skim(0.0).replace("G00 X0. Y0.\nT91\n", go_on);
        clean(&go(&format!("{a}M00\n{more}")));
    }
}
