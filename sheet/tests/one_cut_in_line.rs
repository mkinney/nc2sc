//! A piece in a notch and the part round it in one cut, with the mouth cut in line with the top of the
//! part: a piece that is missed there is a warning with its place (#188). And the pieces that are still
//! missed with no message. Provenance: our own programs; the first one is from the issue.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::process::ProcessOptions;
use nc2sc_sheet::{Config, Report};

fn with(path: &[[f64; 2]], process: ProcessOptions) -> Report {
    let word = |p: &[f64; 2]| format!("X{:.3} Y{:.3}", p[0], p[1]);
    let blocks = path[1..].iter().map(|p| format!("G1 {} F1000.\n", word(p)));
    let cfg = Config {
        offset_path: true,
        process,
        ..config()
    };
    let blocks: String = blocks.collect();
    go_with(&[cut(&word(&path[0]), blocks.trim_end())], &cfg).report
}

fn plain(path: &[[f64; 2]]) -> Report {
    with(path, ProcessOptions::default())
}

/// A plate of 60 by 40 mm with a piece of `wide` by `deep` mm in a notch from X25. The notch first, then
/// the plate, and the top goes on over the mouth and stops `gap` mm short.
fn in_line(wide: f64, deep: f64, gap: f64) -> Vec<[f64; 2]> {
    let (right, floor) = (25.0 + wide, 40.0 - deep);
    vec![
        [right, 46.0],
        [right, floor],
        [25.0, floor],
        [25.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 40.0],
        [25.0 + gap, 40.0],
        [25.0 + gap, 46.0],
    ]
}

fn turned(mut path: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    path.reverse();
    path
}

fn mirrored(path: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    path.into_iter().map(|[x, y]| [60.0 - x, y]).collect()
}

#[test]
fn a_piece_missed_in_line_with_the_top_is_a_warning() {
    // The program of the issue, and the same contour the other way round.
    for path in [in_line(10.0, 30.0, 2.0), turned(in_line(10.0, 30.0, 2.0))] {
        let r = plain(&path);
        assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
        assert!(r.pass);
        let text = &r.issues[0].text;
        for part in [
            "between X25.000 Y10.000 and X35.000 Y40.000 (mm) stays on the sheet",
            "held by the 2.000 mm at X26.000 Y40.000",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }
}

#[test]
fn the_size_the_gap_and_the_side_do_not_hide_it() {
    for (wide, deep) in [(10.0, 30.0), (12.0, 12.0), (30.0, 12.0), (31.0, 36.0)] {
        for gap in [1.5, 2.0, 3.0] {
            let path = in_line(wide, deep, gap);
            for path in [path.clone(), turned(path.clone()), mirrored(path)] {
                let r = plain(&path);
                let what = format!("{wide} by {deep}, {gap}, {:?}: {:?}", path[0], r.issues);
                assert_eq!(rules(&r), ["open-cut"], "{what}");
                assert!(r.pass, "{what}");
            }
        }
    }
}

#[test]
fn a_piece_that_comes_out_is_not_named() {
    for (wide, deep) in [(10.0, 30.0), (12.0, 12.0), (30.0, 12.0)] {
        let path = in_line(wide, deep, 0.0);
        // The other way round the plate is loose first, and the cut goes on in it: its own error, as before.
        for (path, found) in [
            (path.clone(), &[][..]),
            (turned(path), &["cut-after-drop"][..]),
        ] {
            let r = plain(&path);
            assert_eq!(rules(&r), found, "{wide} by {deep}: {:?}", r.issues);
            assert_eq!(of(&r, Kind::Part).len(), 2, "{wide} by {deep}");
        }
    }
}

#[test]
fn it_can_be_a_tab_or_stay() {
    for path in [in_line(10.0, 30.0, 2.0), turned(in_line(10.0, 30.0, 2.0))] {
        // 2 mm between the two places: a kerf less is metal.
        let tabs = |tabs| ProcessOptions {
            tabs: Some(tabs),
            ..ProcessOptions::default()
        };
        let r = with(&path, tabs(1.0));
        assert_eq!(rules(&r), [""; 0], "{:?}", r.issues);
        let notes = r.issues.iter().filter(|i| i.rule == "tab");
        assert_eq!(notes.count(), 1, "{:?}", r.issues);
        assert_eq!(rules(&with(&path, tabs(0.5))), ["open-cut"]);
        let stay = ProcessOptions {
            may_stay: vec![[30.0, 30.0]],
            ..ProcessOptions::default()
        };
        let r = with(&path, stay);
        assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
        assert!(r.issues[0].text.contains("--may-stay says that it may"));
    }
}

#[test]
fn an_open_notch_cut_first_has_no_finding() {
    // The top stops at the lip, or goes on over it by less than a kerf.
    for past in [0.0, 0.5] {
        for wide in [6.0, 10.0, 20.0] {
            let path = in_line(wide, 30.0, wide - past);
            for path in [path.clone(), turned(path)] {
                let r = plain(&path);
                assert_eq!(rules(&r), [""; 0], "{wide}, {past}: {:?}", r.issues);
                assert_eq!(of(&r, Kind::Part).len(), 1, "{wide}, {past}");
            }
        }
    }
}

#[test]
fn an_open_notch_cut_first_with_loops_at_its_lips_has_no_finding() {
    // Flat and steep loops of 5 mm in the scrap of a notch of 14 mm. The cut starts at the right lip, and
    // the loop there comes last.
    for degrees in [6.0_f64, 10.0, 20.0, 45.0] {
        let high = 40.0 + 5.0 * degrees.to_radians().tan();
        let path = vec![
            [39.0, 48.0],
            [39.0, 10.0],
            [25.0, 10.0],
            [25.0, high],
            [30.0, 40.0],
            [0.0, 40.0],
            [0.0, 0.0],
            [60.0, 0.0],
            [60.0, 40.0],
            [34.0, 40.0],
            [39.0, high],
        ];
        for path in [path.clone(), turned(path)] {
            let r = plain(&path);
            let at_mouth = r.issues.iter().filter(|i| i.rule == "open-cut");
            assert_eq!(at_mouth.count(), 0, "{degrees}: {:?}", r.issues);
        }
    }
}

#[test]
fn each_notch_is_said_once() {
    // Two pieces of 10 by 30 mm: the first one is missed on a line of its own, the second one in line with
    // the top, after the plate came out.
    let path = [
        [70.0, 46.0],
        [70.0, 10.0],
        [60.0, 10.0],
        [60.0, 40.0],
        [22.0, 40.0],
        [30.0, 40.0],
        [30.0, 10.0],
        [20.0, 10.0],
        [20.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [100.0, 0.0],
        [100.0, 40.0],
        [62.0, 40.0],
        [62.0, 46.0],
    ];
    for path in [path.to_vec(), turned(path.to_vec())] {
        let r = plain(&path);
        assert_eq!(rules(&r), ["open-cut"; 2], "{:?}", r.issues);
        for place in ["X21.000 Y40.000", "X61.000 Y40.000"] {
            let said = r.issues.iter().filter(|i| i.text.contains(place));
            assert_eq!(said.count(), 1, "{place}: {:?}", r.issues);
        }
    }
}

#[test]
fn a_piece_hardly_wider_than_its_gap_has_no_message() {
    // A known limit, in kerfs: up to 1.5 wider than its gap it is not named, from 3.5 on it is.
    for (wide, gap, found) in [
        (3.0, 2.0, &[][..]),
        (4.0, 3.0, &[]),
        (6.0, 4.5, &[]),
        (5.0, 1.5, &["open-cut"]),
        (7.0, 3.0, &["open-cut"]),
        (8.0, 4.5, &["open-cut"]),
    ] {
        for path in [in_line(wide, 12.0, gap), turned(in_line(wide, 12.0, gap))] {
            let r = plain(&path);
            assert_eq!(rules(&r), found, "{wide}, {gap}: {:?}", r.issues);
        }
    }
    // Why: a right slot of 4 mm with a lead of 1 mm from its scrap has the same path.
    let slot = [
        [28.0, 40.0],
        [29.0, 40.0],
        [29.0, 28.0],
        [25.0, 28.0],
        [25.0, 40.0],
        [0.0, 40.0],
        [0.0, 0.0],
        [60.0, 0.0],
        [60.0, 40.0],
        [29.0, 40.0],
    ];
    let r = plain(&slot);
    assert!(r.pass, "{:?}", r.issues);
    assert!(!rules(&r).contains(&"open-cut"), "{:?}", r.issues);
}

#[test]
fn a_piece_with_its_side_at_the_mouth_forgotten_has_no_message() {
    // A known limit: this is the path of an open notch, and nothing in it says that a piece is wanted.
    let mut path = in_line(10.0, 30.0, 10.0);
    path[9] = [36.0, 46.0];
    for path in [path.clone(), turned(path)] {
        let r = plain(&path);
        assert_eq!(rules(&r), [""; 0], "{:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
}
