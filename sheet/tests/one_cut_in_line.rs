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
fn a_piece_that_comes_out_has_no_finding() {
    for (wide, deep) in [(10.0, 30.0), (12.0, 12.0), (30.0, 12.0)] {
        for path in [in_line(wide, deep, 0.0), turned(in_line(wide, deep, 0.0))] {
            let r = plain(&path);
            assert_eq!(rules(&r), [""; 0], "{wide} by {deep}: {:?}", r.issues);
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

/// The same missed piece as [`in_line`], with the lead-in on the line of the mouth and the plate last.
fn across_first(wide: f64, deep: f64, gap: f64) -> Vec<[f64; 2]> {
    let mut path = in_line(wide, deep, gap);
    path.truncate(8);
    path[0] = [25.0 + wide, 40.0];
    path.push([25.0 + wide, 40.0]);
    path.splice(0..0, [[25.0 + gap, 46.0], [25.0 + gap, 40.0]]);
    path
}

#[test]
fn a_piece_hardly_wider_than_its_gap_has_no_message() {
    // Known limit: from two kerfs wider than the gap on, the piece is named.
    let mut wrong = Vec::new();
    for wide in [3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0] {
        for deep in [5.0, 12.0, 30.0] {
            for gap in [1.5, 2.0, 3.0, 4.0, 4.8] {
                if gap >= wide {
                    continue;
                }
                for path in [in_line(wide, deep, gap), across_first(wide, deep, gap)] {
                    let r = plain(&path);
                    let named = rules(&r) == ["open-cut"];
                    if named != (wide - gap > 2.0) {
                        wrong.push(format!(
                            "{wide} {deep} {gap} {:?}: {:?}",
                            path[0],
                            rules(&r)
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}
