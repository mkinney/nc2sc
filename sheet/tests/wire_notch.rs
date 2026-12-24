//! Wire EDM programs (#28): a lead that goes past the programmed edge, a pass that is no skim of the
//! one before it, and an offset that is not read.
//! Provenance: our own programs; the codes from data/ncfacts/sodick-edm.jsonl.

mod wire_common;

use nc2sc_sheet::wire;
use wire_common::*;

#[test]
fn a_lead_past_the_edge_is_an_error_at_each_depth() {
    let die = opening(0.0, "G41");
    for to in ["5.05", "5.1", "5.25", "5.5", "5.75", "5.9", "6.5"] {
        for stop in ["", "M00\n"] {
            let r = go(&die.replace("G40 X0.", &format!("{stop}G40 X{to}\nX0.")));
            let found = errors(&r).contains(&"lead-out-in-part");
            assert!(found, "out {to}: {:?}", r.issues);
        }
        let first = format!("G01 X{to} Y0.\nG41 H001\nX5.");
        let r = go(&die.replace("G41 H001\nG01 X5. Y0.", &first));
        assert!(!errors(&r).is_empty(), "in {to}: {:?}", r.issues);
    }
    // Into the wall on the other side, after the slug is out.
    let r = go(&die.replace("G40 X0.", "M00\nG40 X-5.3\nX0."));
    let found = errors(&r).contains(&"lead-out-in-part");
    assert!(found, "{:?}", r.issues);
    for to in ["0.1", "0.3", "0.6"] {
        let r = go(&punch().replace("G40 X-5.", &format!("G40 X{to}\nX-5.")));
        assert!(!errors(&r).is_empty(), "{to}: {:?}", r.issues);
    }
}

/// The middle of the wire stays inside of the edge, but its kerf goes past it.
#[test]
fn a_notch_of_less_than_half_a_kerf_is_a_warning() {
    let r = go(&opening(0.0, "G41").replace("G40 X0.", "M00\nG40 X4.9\nX0."));
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["lead-out-in-part"], "{:?}", r.issues);
}

/// A skim with another size than the rough pass cuts a ring of its own.
#[test]
fn a_pass_that_is_no_skim_is_told() {
    let two = |by: &str| {
        let skim = format!(
            "M00\nC002\nG41 H002\nG01 X{by} Y0.\nY{by}\nX-{by}\nY-{by}\nX{by}\nY0.\nG40 X0.\n"
        );
        opening(0.0, "G41") + &skim
    };
    clean(&go(&two("5.")));
    for by in ["5.3", "6.", "8."] {
        for text in [two(by), two(by).replace("M00\n", "T90\nM00\nT91\n")] {
            let r = go(&text);
            let found = warnings(&r).contains(&"skim-order");
            assert!(found, "{by}: {:?}", r.issues);
        }
    }
}

#[test]
fn a_negative_offset_is_refused_with_its_reason() {
    let e = wire::Options::list("--offset", 'H', "H001=-0.0381").unwrap_err();
    assert!(e.contains("negative"), "{e}");
    let r = go(&opening(0.0, "G41").replace("H001", "H-001"));
    let mut found = r.issues.iter().filter(|i| i.rule == "wire-offset");
    assert!(found.any(|i| i.text.contains("negative")), "{:?}", r.issues);
}

/// The lead goes back to the start hole, so the piece comes free, but its contour is not whole.
#[test]
fn a_contour_that_only_its_leads_close_is_an_error() {
    for y in ["9.9", "9.7", "9.5", "9.", "7.", "3."] {
        let short = punch().replace("X0.\nY10.\nG40 X-5.", &format!("X0.\nY{y}\nG40 X-5. Y10."));
        let r = go(&short);
        assert_eq!(errors(&r), ["not-closed"], "{y}: {:?}", r.issues);
    }
    for y in ["-.1", "-.5", "-1.", "-3."] {
        let die = opening(0.0, "G41").replace("Y0.\nG40 X0.", &format!("Y{y}\nG40 X0. Y0."));
        let r = go(&die);
        assert_eq!(errors(&r), ["not-closed"], "{y}: {:?}", r.issues);
        if y == "-3." {
            continue;
        }
        // Another pass cuts the rest.
        let rest = "M00\nC001\nG41 H001\nG01 X5. Y-4.\nY1.\nG40 X0. Y0.\n";
        let r = go(&(die + rest));
        assert_eq!(errors(&r), Vec::<&str>::new(), "{y}: {:?}", r.issues);
    }
}

/// With no offset the program does not say where the edge is: the report says so.
#[test]
fn what_is_not_checked_without_an_offset_is_said() {
    let mut cfg = config();
    cfg.kerf = Some(0.4);
    cfg.offset_path = true;
    let text = opening(0.0, "G41")
        .replace("G41 H001\n", "")
        .replace("G40 ", "");
    let r = go_with(&text, &cfg);
    clean(&r);
    assert!(r.issues.iter().any(|i| i.rule == "no-kerf-offset"));
}
