//! Wire EDM programs (#28): a contour that does not close beside others that do, and a slit in what
//! you keep.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report};
use wire_common::*;

/// Punches of 8 by 8 mm at X`x` Y0 in one threading; each one ends its contour with `last`.
fn row(offset: bool, last: &[&str]) -> Report {
    let mut text = String::from("G00 X4. Y-3.\nT91\nC001\n");
    let (on, off) = if offset {
        ("G41 H001\n", "G40 ")
    } else {
        ("", "")
    };
    for (k, last) in last.iter().enumerate() {
        let x = |by: f64| format!("X{:.1}", 12.0 * k as f64 + by);
        let last = last.replace("START", &x(4.0)).replace("SHORT", &x(5.0));
        text += &format!(
            "G01 {} Y-3.\n{on}G01 {} Y0.\n{}\nY8.\n{}\n{last}{off}Y-3.\n",
            x(4.0),
            x(4.0),
            x(0.0),
            x(8.0)
        );
    }
    let cfg = if offset { config() } else { moved() };
    go_with(&text, &cfg)
}

fn moved() -> Config {
    Config {
        kerf: Some(0.4),
        offset_path: true,
        ..config()
    }
}

const WHOLE: &str = "Y0.\nSTART\n";
/// It stops 1 mm before its start.
const SHORT: &str = "Y0.\nSHORT\n";
/// Its last side is not there: the wire goes away from the corner.
const SIDE: &str = "";

#[test]
fn each_contour_of_one_threading_has_to_close() {
    for offset in [true, false] {
        let r = row(offset, &[WHOLE, WHOLE, WHOLE]);
        assert_eq!(errors(&r), Vec::<&str>::new(), "{offset}: {:?}", r.issues);
        assert_eq!(warnings(&r), ["slug-drop"], "{offset}: {:?}", r.issues);
        assert_eq!(pieces(&r, Kind::Part).len(), 3);
        for bad in [[SHORT, WHOLE, WHOLE], [WHOLE, SHORT, WHOLE]] {
            let r = row(offset, &bad);
            assert_eq!(errors(&r), ["not-closed"], "{offset}: {:?}", r.issues);
            assert_eq!(pieces(&r, Kind::Part).len(), 2);
        }
        let r = row(offset, &[WHOLE, SHORT]);
        assert_eq!(errors(&r), ["not-closed"], "{offset}: {:?}", r.issues);
        // Two that do not close hang together: one stretch, one error.
        let r = row(offset, &[SHORT, SHORT, WHOLE]);
        assert_eq!(errors(&r), ["not-closed"], "{offset}: {:?}", r.issues);
    }
}

#[test]
fn a_contour_with_a_side_missing_is_told() {
    let r = row(true, &[SIDE, WHOLE]);
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["open-cut"], "{:?}", r.issues);
}

/// The bore ends 1 mm short, so it stays in the punch that the outside lets go.
#[test]
fn a_bore_that_stays_open_is_not_a_tab() {
    let bore = |last: &str| {
        let outside = "G00 X-5. Y10.\nT91\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY10.\nX-5.\n";
        go_with(
            &format!(
                "G00 X10. Y10.\nT91\nC001\nG01 X13. Y10.\nY13.\nX7.\nY7.\nX13.\n{last}\nT90\nM00\n{outside}"
            ),
            &moved(),
        )
    };
    let r = bore("Y10.\nX10.");
    clean(&r);
    assert_eq!(pieces(&r, Kind::Part).len(), 1);
    let r = bore("Y9.\nX12.");
    assert_eq!(errors(&r), ["not-closed"], "{:?}", r.issues);
}

/// A lead-in of its own condition, and a contour with a condition for each side.
#[test]
fn a_contour_in_many_conditions_is_right() {
    let mut cfg = config();
    cfg.wire.kerfs = [(1, 0.4), (2, 0.4), (3, 0.4)].into();
    cfg.wire.offsets = [(1, 0.2)].into();
    let r = go_with(
        "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X-2. Y10.\nX0.\nC002\nY20.\nC003\nX20.\nC002\nY0.\nC003\nX0.\nC002\nY10.\nC001\nG40 X-5.\n",
        &cfg,
    );
    clean(&r);
    assert_eq!(pieces(&r, Kind::Part).len(), 1);
}

#[test]
fn a_slit_in_what_stays_is_an_error() {
    let die = opening(0.0, "G41");
    clean(&go(&die));
    for (from, to) in [
        // The lead-out goes into the die and comes back; the block ends at X40.
        ("G40 X0.", "G40 X12.\nX0."),
        ("G40 X0.", "G40 X35.\nX0."),
        // The lead-in goes too far.
        ("G41 H001\nG01 X5. Y0.", "G01 X12. Y0.\nG41 H001\nX5."),
    ] {
        assert!(die.contains(from));
        let r = go(&die.replace(from, to));
        assert_eq!(errors(&r), ["lead-out-in-part"], "{to}: {:?}", r.issues);
    }
    // Out over the edge of the block and back: the die is open.
    let r = go(&die.replace("G40 X0.", "G40 X45.\nX0."));
    assert_eq!(
        errors(&r),
        ["off-sheet", "lead-out-in-part"],
        "{:?}",
        r.issues
    );
    // With no offset it can be a relief that somebody wants: a warning.
    let r = go_with(
        "G00 X0. Y0.\nT91\nC001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nX12.\nX0.\n",
        &moved(),
    );
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    let slug = "slug-drop";
    assert_eq!(warnings(&r), ["lead-out-in-part", slug], "{:?}", r.issues);
}

/// The way out and the way back are not one line, so a corner of the die falls out.
#[test]
fn a_lead_that_takes_a_corner_out_is_an_error() {
    let die = opening(0.0, "G41");
    for (from, to) in [
        ("G40 X0.", "G40 X12. Y7.\nX0. Y0."),
        ("G41 H001\nG01", "G01 X12. Y-4.\nX0. Y0.\nG41 H001"),
    ] {
        assert!(die.contains(from));
        let r = go(&die.replace(from, to));
        assert_eq!(errors(&r), ["lead-out-in-part"], "{to}: {:?}", r.issues);
    }
    // With no offset it looks like a contour, but the slug is loose then.
    let r = go_with(
        "G00 X0. Y0.\nT91\nC001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nX12. Y7.\nX0. Y0.\n",
        &moved(),
    );
    assert_eq!(warnings(&r), ["slug-drop"], "{:?}", r.issues);
}

/// The lead-out is a pass of its own, with another condition.
#[test]
fn a_slit_in_a_pass_of_its_own_is_an_error() {
    let mut cfg = config();
    cfg.kerf = Some(0.4);
    let r = go_with(
        &opening(0.0, "G41").replace("G40 X0.", "C002\nG40 X12.\nX0."),
        &cfg,
    );
    assert_eq!(errors(&r), ["lead-out-in-part"], "{:?}", r.issues);
}

/// A slot of 2 mm that ends 1.5 mm short: the gap is nearly as wide as the slot.
#[test]
fn a_narrow_slot_that_does_not_close_is_an_error() {
    let slot = |end: &str| {
        go(&format!(
            "G00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X0. Y1.\nX-2.\nY-1.\nX25.\nY1.\nX{end}\nG40 Y0.\n"
        ))
    };
    clean(&slot("0."));
    assert_eq!(errors(&slot("1.5")), ["not-closed"]);
}
