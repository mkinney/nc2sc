//! A piece in a notch, and the part round the notch, in one single cut: a piece that is missed at the
//! mouth is a warning with its place, and no right part is refused (#186). Provenance: our own programs.

mod common;

use common::*;
use gcode_sim::issue::Issue;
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
fn a_piece_missed_in_a_notch_in_one_cut_is_a_warning() {
    // The program of the issue.
    let blocks = "G1 Y40. F1000.\nX35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    let r = with(blocks, "X27. Y46.", &[]);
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

#[test]
fn a_right_part_with_a_corner_in_its_lead_passes() {
    // The lead turns 2 mm below the mouth of an open notch, or on its line: that is the path of the issue.
    let rest = "X35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    for (x, pierce, corner) in [
        (27.0, 41.0, 38.0),
        (26.5, 41.0, 38.0),
        (30.0, 41.0, 38.0),
        (27.0, 39.5, 38.0),
        (27.0, 46.0, 40.0),
    ] {
        let end = if corner < 40.0 { "\nY38." } else { "" };
        let blocks = format!("G1 Y{corner:.1} F1000.\n{rest}{end}");
        let r = with(&blocks, &format!("X{x:.1} Y{pierce:.1}"), &[]);
        let what = format!("{x}, {pierce}, {corner}: {:?}", r.issues);
        assert_eq!(rules(&r), ["open-cut"], "{what}");
        assert!(r.pass, "{what}");
        assert_eq!(of(&r, Kind::Part).len(), 1, "{what}");
    }
}

#[test]
fn a_right_part_with_an_overcut_at_its_lip_passes() {
    // The top goes 3 mm past the lip of an open notch of 5 mm and comes back, for a sharp corner. No lead
    // is near it.
    let blocks = "G1 Y40. F1000.\nX0.\nY0.\nX60.\nY40.\nX32.\nX35.\nY10.\nX30.\nY40.\nX10.\nY46.";
    let r = with(blocks, "X10. Y46.", &[]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
}

#[test]
fn missed_pieces_of_other_shapes_are_named() {
    for floor in [
        "X30. Y10.",
        "X35. Y10.\nX20.\nY20.\nX25.",
        "X38. Y10.\nX22.",
        "X32. Y10.\nX28.",
        "X35. Y30.\nX30. Y20.\nX25. Y30.",
        "X35. Y25.\nG2 X25. I-5. J0.\nG1",
        "X35. Y25.\nX40.\nY10.\nX25.",
    ] {
        for x in ["X27.", "X28."] {
            let blocks =
                format!("G1 Y40. F1000.\nX35.\n{floor}\nX25. Y40.\nX0.\nY0.\nX60.\nY40.\nX35.");
            let r = with(&blocks, &format!("{x} Y46."), &[]);
            assert_eq!(rules(&r), ["open-cut"], "{floor}, {x}: {:?}", r.issues);
            assert!(
                r.issues[0].text.contains("stays on the sheet, held by"),
                "{floor}, {x}"
            );
        }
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
                assert_eq!(rules(&r), ["open-cut"], "{what}");
                assert!(r.pass, "{what}");
            }
        }
    }
}

#[test]
fn each_notch_of_the_part_is_named() {
    // A plate of 100 by 40 mm with two notches: each piece is missed by 2 mm at its mouth.
    let blocks = "G1 Y40. F1000.\nX30.\nY10.\nX20.\nY40.\nX0.\nY0.\nX100.\nY40.\nX62.\nX70.\nY10.\nX60.\nY40.\nX30.\nY46.";
    let r = with(blocks, "X22. Y46.", &[]);
    assert_eq!(rules(&r), ["open-cut"; 2], "{:?}", r.issues);
    for place in ["X21.000 Y40.000", "X61.000 Y40.000"] {
        assert!(r.issues.iter().any(|i| i.text.contains(place)), "{place}");
    }
    // The user lets one of them stay: each one is said once still.
    let r = with(blocks, "X22. Y46.", &[[65.0, 20.0]]);
    assert_eq!(rules(&r), ["open-cut"; 2], "{:?}", r.issues);
    let stays = |i: &&Issue| i.text.contains("--may-stay says that it may");
    assert_eq!(r.issues.iter().filter(stays).count(), 1, "{:?}", r.issues);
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

/// A plate of 60 by 40 mm with an open notch round X30, 30 mm deep, and a loop of `size` mm at each lip:
/// the path goes past the corner and comes back to it square to its first way.
fn looped(wide: f64, size: f64, shape: &str) -> String {
    let (a, b) = (30.0 - wide / 2.0, 30.0 + wide / 2.0);
    // Three quarters of a circle for the round loop.
    let r = size / 2.0;
    let side = if shape == "round" { r } else { size };
    let (left, right, top) = (a + side, b - side, 40.0 + side);
    let [first, last] = match shape {
        "square" => [
            format!("G1 X{right:.3} Y{top:.3}"),
            format!("G1 X{left:.3} Y{top:.3}\nG1 X{left:.3} Y40."),
        ],
        "triangle" => [String::new(), format!("G1 X{left:.3} Y40.")],
        _ => [
            format!("G2 X{b:.3} Y{top:.3} I0. J{r:.3}"),
            format!("G2 X{left:.3} Y40. I{r:.3} J0."),
        ],
    };
    format!(
        "G1 Y40. F1000.\nX0.\nY0.\nX60.\nY40.\nX{right:.3}\n{first}\nG1 X{b:.3} Y{top:.3}\nY10.\nX{a:.3}\nY{top:.3}\n{last}\nG1 X10. Y40."
    )
}

#[test]
fn an_open_notch_with_loops_at_its_lips_has_no_finding() {
    // What is inside of a loop is a slug: the cut along it does not go across the mouth.
    let mut wrong = Vec::new();
    for shape in ["square", "triangle", "round"] {
        for (wide, size) in [(8.0, 3.0), (8.0, 2.0), (10.0, 4.0), (15.0, 5.0)] {
            let r = with(&looped(wide, size, shape), "X10. Y46.", &[]);
            if !rules(&r).is_empty() {
                wrong.push(format!("{shape} {wide} {size}: {:?}", r.issues));
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_piece_missed_behind_a_loop_is_named() {
    // The program of the issue, with a loop at the right corner of the piece.
    let blocks = "G1 Y40. F1000.\nX38.\nY43.\nX35.\nY10.\nX25.\nY40.\nX0.\nY0.\nX60.\nY40.\nX35.";
    let r = with(blocks, "X27. Y46.", &[]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
}

#[test]
fn a_lead_in_straight_to_the_lip_of_a_slot_has_no_finding() {
    // A slot of 4 mm. A flat lead-in goes over its mouth: a warning, because the part is right.
    let round = "G1 X32. Y40. F1000.\nY10.\nX28.\nY40.\nX0.\nY0.\nX60.\nY40.\nX32.";
    let r = with(round, "X32. Y46.", &[]);
    assert_eq!(rules(&r), [""; 0], "{:?}", r.issues);
    let r = with(round, "X24. Y46.", &[]);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    assert!(r.pass);
}

/// The issues with `--tabs`.
fn tabs(blocks: &str, at: &str, tab: f64) -> Report {
    let cfg = Config {
        offset_path: true,
        process: ProcessOptions {
            tabs: Some(tab),
            ..ProcessOptions::default()
        },
        ..config()
    };
    go_with(&[cut(at, blocks)], &cfg).report
}

#[test]
fn a_gap_within_the_tab_width_is_a_tab() {
    // 2 mm between the two places of the path: a kerf less is metal.
    for turned in [false, true] {
        let (at, blocks) = plate(10.0, 30.0, 2.0, turned);
        for tab in [1.0, 2.0, 3.0] {
            let r = tabs(&blocks, &at, tab);
            let what = format!("{turned}, {tab}: {:?}", r.issues);
            assert_eq!(rules(&r), [""; 0], "{what}");
            assert!(r.pass, "{what}");
            let mut notes = r.issues.iter().filter(|i| i.rule == "tab");
            let text = &notes.next().expect("a note").text;
            assert!(text.contains("a tab of 1.000 mm"), "{what}");
            assert!(notes.next().is_none(), "{what}");
        }
        // Wider than the tab: the warning, as with no option.
        let r = tabs(&blocks, &at, 0.5);
        assert_eq!(rules(&r), ["open-cut"], "{turned}: {:?}", r.issues);
    }
    // The gap that is nearly as wide as the piece is a tab too, when the user says so.
    let (at, blocks) = plate(24.0, 5.0, 4.2, false);
    assert_eq!(rules(&tabs(&blocks, &at, 3.2)), [""; 0]);
    assert_eq!(rules(&tabs(&blocks, &at, 3.0)), ["open-cut"]);
}

#[test]
fn a_tab_in_one_notch_does_not_hide_the_other_one() {
    // 1.5 mm at the first piece, 3 mm at the second one.
    let blocks = "G1 Y40. F1000.\nX30.\nY10.\nX20.\nY40.\nX0.\nY0.\nX100.\nY40.\nX63.\nX70.\nY10.\nX60.\nY40.\nX30.\nY46.";
    let r = tabs(blocks, "X21.5 Y46.", 1.0);
    assert_eq!(rules(&r), ["open-cut"], "{:?}", r.issues);
    let text = |rule: &str| r.issues.iter().find(|i| i.rule == rule).map(|i| &i.text);
    assert!(text("open-cut").is_some_and(|t| t.contains("X60.000 Y10.000")));
    assert!(text("tab").is_some_and(|t| t.contains("a tab of 0.500 mm")));
}

#[test]
fn a_place_of_may_stay_counts_in_one_cut() {
    // Also for a gap that is nearly as wide as the piece.
    for (wide, deep, gap) in [(10.0, 30.0, 2.0), (24.0, 5.0, 4.2)] {
        let (at, blocks) = plate(wide, deep, gap, false);
        let r = with(&blocks, &at, &[[30.0, 38.0]]);
        assert_eq!(rules(&r), ["open-cut"], "{gap}: {:?}", r.issues);
        assert!(r.issues[0].text.contains("--may-stay says that it may"));
        assert!(r.pass);
    }
    let (at, blocks) = plate(10.0, 30.0, 2.0, false);
    // A place on the plate lets nothing stay.
    let r = with(&blocks, &at, &[[10.0, 20.0]]);
    let mut found = rules(&r);
    found.sort_unstable();
    assert_eq!(found, ["may-stay", "open-cut"], "{:?}", r.issues);
}
