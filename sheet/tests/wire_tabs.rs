//! Wire EDM programs (#28): contours that come to earlier ones and are no skim of them: the cut of a tab, a
//! ring, openings that overlap, and a second time round with the offset left on.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::Report;
use wire_common::*;

fn refused(r: &Report) -> bool {
    errors(r).contains(&"skim-order")
}

/// The skim goes on in the first pass's G41, so nothing says where the first one ends.
#[test]
fn a_second_time_round_with_no_new_offset_is_refused() {
    for left in ["-5.", "-5.3", "-4.7"] {
        let more = format!("\nM00\nC002\nY5.\nX{left}\nY-5.\nX5.\nY0.\nG40 X0.");
        let r = go(&opening(0.0, "G41").replace("\nG40 X0.", &more));
        assert!(refused(&r), "{left}: {:?}", r.issues);
    }
}

/// A round punch of 20 mm with a tab of 30 degrees, which `tab` cuts last: from X-9.6593 Y2.5882 to
/// X-9.6593 Y-2.5882.
fn round_punch(tab: &str) -> Report {
    go(&format!(
        "G00 X-15. Y-4.\nT91\nC001\nG42 H001\nG01 X-9.6593 Y-2.5882\n\
         G03 X-9.6593 Y2.5882 I9.6593 J2.5882\nG40 G01 X-15. Y4.\nM00\n\
         G42 H001\nG01 X-9.6593 Y2.5882\n{tab}\nG40 G01 X-15. Y-4.\n"
    ))
}

#[test]
fn the_cut_of_a_tab_goes_on_as_the_edge_does() {
    let r = round_punch("G03 X-9.6593 Y-2.5882 I9.6593 J-2.5882");
    assert!(errors(&r).is_empty(), "{:?}", r.issues);
    // A line for the arc, and an arc round another middle: each cuts another edge.
    for tab in [
        "G01 X-9.6593 Y-2.5882",
        "G03 X-9.6593 Y-2.5882 I4.6593 J-2.5882",
    ] {
        let r = round_punch(tab);
        assert!(refused(&r), "{tab}: {:?}", r.issues);
    }
}

/// A punch of 20 by 20 mm on a tab from Y8 to Y10, and the cut of the tab.
fn on_tab(cut: &str) -> Report {
    go(&format!(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY8.\nG40 X-5.\n\
         M00\nG41 H001\n{cut}G40 X-5.\n"
    ))
}

#[test]
fn a_tab_that_is_cut_beside_the_edge_is_refused() {
    let r = on_tab("G01 X0. Y7.\nY11.\n");
    assert!(errors(&r).is_empty(), "{:?}", r.issues);
    for cut in [
        "G01 X.1 Y7.\nY11.\n",
        "G01 X-.1 Y7.\nY11.\n",
        "G01 X0. Y7.\nX.3 Y11.\n",
        "G01 X0. Y7.\nY9.\nX.2\nY11.\n",
        // Past the corner of the punch.
        "G01 X0. Y7.\nY22.\n",
    ] {
        let r = on_tab(cut);
        assert!(refused(&r), "{cut}: {:?}", r.issues);
    }
}

/// Two openings that share material: one of the places is wrong, or it cannot be checked.
#[test]
fn two_openings_that_overlap_are_refused() {
    let two = |x: f64| {
        let (a, b) = (opening(0.0, "G41"), opening(x, "G41"));
        go(&format!("{a}M00\nT90\n{b}"))
    };
    for x in [11.0, 18.0] {
        clean(&two(x));
    }
    for x in [1.0, 5.0, 8.0, 9.0, 10.0] {
        let r = two(x);
        assert!(refused(&r), "{x}: {:?}", r.issues);
    }
}

/// An opening, and then the punch round it from another hole.
#[test]
fn a_ring_is_right() {
    clean(&go(&format!(
        "{}M00\nT90\nG00 X-12. Y0.\nT91\nG41 H001\nG01 X-8. Y0.\nY8.\nX8.\nY-8.\nX-8.\nY0.\nG40 X-12.\n",
        opening(0.0, "G41")
    )));
}

/// A skim with no offset cuts half a kerf past the edge.
#[test]
fn a_skim_that_lost_its_offset_is_told() {
    let skim = "C002\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nX0.\n";
    let r = go(&format!("{}M00\n{skim}", opening(0.0, "G41")));
    assert!(!r.pass, "{:?}", r.issues);
}
