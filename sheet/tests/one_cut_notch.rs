//! A piece in a notch, and the part round the notch, in one single cut: a piece that is missed at the
//! mouth is an error, and a right part has no new finding (#186). Provenance: our own programs.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report};

fn with(blocks: &str, at: &str, places: &[[f64; 2]]) -> Report {
    let cfg = Config {
        offset_path: true,
        process: ProcessOptions {
            may_stay: places.to_vec(),
            ..ProcessOptions::default()
        },
        ..config()
    };
    go_with(&[cut(at, blocks)], &cfg).report
}

/// A plate of 60 by 40 mm with a piece of `wide` by `deep` mm in a notch from X25, and a last side of
/// the piece that stops `gap` mm short. The piece first, then the plate; `turned` goes the other way
/// along the same path, so the plate comes first.
fn plate(wide: f64, deep: f64, gap: f64, turned: bool) -> (String, String) {
    let (right, floor) = (25.0 + wide, 40.0 - deep);
    let mut path = vec![
        [25.0 + gap, 46.0],
        [25.0 + gap, 40.0],
        [right, 40.0],
        [right, floor],
        [25.0, floor],
        [25.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 40.0],
        [right, 40.0],
        [right, 46.0],
    ];
    if turned {
        path.reverse();
    }
    let word = |p: &[f64; 2]| format!("X{:.3} Y{:.3}", p[0], p[1]);
    let blocks: Vec<String> = path[1..]
        .iter()
        .map(|p| format!("G1 {} F1000.", word(p)))
        .collect();
    (word(&path[0]), blocks.join("\n"))
}

#[test]
fn a_piece_missed_in_a_notch_in_one_cut_is_an_error() {
    // The program of the issue.
    let blocks = "G1 Y40. F1000.\nX35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    let r = with(blocks, "X27. Y46.", &[]);
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(!r.pass);
    let text = &r.issues[0].text;
    for part in [
        "the piece between X25.000 Y10.000 and X35.000 Y40.000 (mm) stays on the sheet",
        "held by the 2.000 mm at X26.000 Y40.000",
        "--may-stay 30.000,",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn the_size_of_the_piece_and_the_way_round_do_not_hide_it() {
    // Deep, square, wide and flat, and nearly as large as the plate round it.
    for (wide, deep) in [(10.0, 30.0), (12.0, 12.0), (30.0, 12.0), (31.0, 36.0)] {
        for gap in [1.5, 2.0, 3.0] {
            for turned in [false, true] {
                let (at, blocks) = plate(wide, deep, gap, turned);
                let r = with(&blocks, &at, &[]);
                let what = format!("{wide} by {deep}, {gap}, {turned}: {:?}", r.issues);
                assert_eq!(rules(&r), ["not-closed"], "{what}");
                assert!(!r.pass, "{what}");
            }
        }
    }
}

#[test]
fn each_notch_of_the_part_is_named() {
    // A plate of 100 by 40 mm with two notches: each piece is missed by 2 mm at its mouth.
    let blocks = "G1 Y40. F1000.\nX30.\nY10.\nX20.\nY40.\nX0.\nY0.\nX100.\nY40.\nX62.\nX70.\nY10.\nX60.\nY40.\nX30.\nY46.";
    let r = with(blocks, "X22. Y46.", &[]);
    assert_eq!(rules(&r), ["not-closed"; 2], "{:?}", r.issues);
    // The user lets one of them stay: the other one is an error still.
    let r = with(blocks, "X22. Y46.", &[[65.0, 20.0]]);
    let mut found = rules(&r);
    found.sort_unstable();
    assert_eq!(found, ["not-closed", "open-cut"], "{:?}", r.issues);
    assert!(!r.pass);
}

#[test]
fn a_gap_nearly_as_wide_as_the_piece_is_a_warning() {
    let (at, blocks) = plate(24.0, 5.0, 4.2, false);
    let r = with(&blocks, &at, &[]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.issues[0].text.contains("4.200 mm"), "{:?}", r.issues);
}

#[test]
fn a_piece_that_comes_out_has_no_finding() {
    for (wide, deep) in [(10.0, 30.0), (12.0, 12.0), (30.0, 12.0), (31.0, 36.0)] {
        for turned in [false, true] {
            let (at, blocks) = plate(wide, deep, 0.0, turned);
            let r = with(&blocks, &at, &[]);
            let what = format!("{wide} by {deep}, {turned}: {:?}", r.issues);
            assert_eq!(rules(&r), [""; 0], "{what}");
            assert_eq!(of(&r, Kind::Part).len(), 2, "{what}");
        }
    }
}

#[test]
fn an_open_notch_with_a_narrow_mouth_has_no_finding() {
    // The neck is 3 mm wide, and the notch behind it 10 or 20 mm. The part is along all of it.
    for half in [5.0, 10.0] {
        let blocks = format!(
            "G1 Y0. F1000.\nX0.\nY40.\nX28.5\nY34.\nX{:.1}\nY15.\nX{:.1}\nY34.\nX31.5\nY40.\nX60.\nY0.\nX20.\nY-6.",
            30.0 - half,
            30.0 + half
        );
        let r = with(&blocks, "X20. Y-6.", &[]);
        assert_eq!(rules(&r), [""; 0], "{half}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}

#[test]
fn scrap_that_the_user_lets_stay_is_a_warning() {
    let (at, blocks) = plate(10.0, 30.0, 2.0, false);
    let r = with(&blocks, &at, &[[30.0, 20.0]]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
    // A place on the plate lets nothing stay.
    let r = with(&blocks, &at, &[[10.0, 20.0]]);
    assert!(rules(&r).contains(&"not-closed"), "{:?}", r.issues);
    assert!(!r.pass);
}
