//! Each check on a program that is wrong in one way, and on the nearest program that is right.
//! Provenance: our own programs.

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, run};

/// The blocks of [`outline`] with one of them changed.
fn outline_with(old: &str, new: &str) -> String {
    let o = outline();
    assert!(o.contains(old), "{old}");
    o.replacen(old, new, 1)
}

#[test]
fn a_path_that_does_not_close_is_an_error() {
    // The last side stops 2.5 mm before the start: about 2 mm of metal holds the part.
    let r = go(&[cut(
        "X20. Y36.",
        "G41.1 D1.\nG1 Y30. F2000.\nX40.\nY0.\nX0.\nY30.\nX17.5\nG40",
    )])
    .report;
    assert_eq!(rules(&r), ["not-closed"], "{:?}", r.issues);
    assert!(of(&r, Kind::Part).is_empty());
    // A slot on purpose is only a warning.
    let r = go(&[cut("X20. Y36.", "G1 X60. F2000.")]).report;
    assert_eq!(rules(&r), ["open-cut"]);
    assert!(r.pass);
}

#[test]
fn a_hole_after_the_outline_is_an_error() {
    let r = go(&[outline(), hole()]).report;
    assert_eq!(rules(&r), ["cut-after-drop"], "{:?}", r.issues);
    // A second part beside the first one is not in the loose piece.
    let next = outline()
        .replace("X20.", "X80.")
        .replace("X40.", "X100.")
        .replace("X0.", "X60.");
    let r = go(&[outline(), next]).report;
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(of(&r, Kind::Part).len(), 2);
}

#[test]
fn a_cut_in_a_part_that_the_same_cut_let_go_is_an_error() {
    let cfg = Config {
        offset_path: true,
        ..config()
    };
    let run = |cuts: &[String]| go_with(cuts, &cfg).report;
    for (at, blocks) in [
        // Two parts with a shared edge, the edge last: the pair is loose when it is cut.
        (
            "X20. Y-5.",
            "G1 Y0. F1000.\nX40.\nY30.\nX0.\nY0.\nX20.\nY35.",
        ),
        // Into the part and back out on the same line.
        (
            "X20. Y40.",
            "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX20.\nY15.\nY40.",
        ),
        // A narrow tab cut off the loose pair in the same straight move that closes it.
        (
            "X13. Y25.",
            "G1 X10. Y20. F1000.\nY30.\nX7.\nY0.\nX40.\nY20.\nX5.",
        ),
    ] {
        let r = run(&[cut(at, blocks)]);
        assert_eq!(rules(&r), ["cut-after-drop"], "{blocks}\n{:?}", r.issues);
        assert!(!r.pass);
    }
    // The shared edge first.
    let r = run(&[cut(
        "X20. Y35.",
        "G1 Y0. F1000.\nX40.\nY30.\nX0.\nY0.\nX20.",
    )]);
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(of(&r, Kind::Part).len(), 2);
    // Past the start on the path that is cut already.
    let r = run(&[cut(
        "X20. Y35.",
        "G1 Y30. F1000.\nX40.\nY0.\nX0.\nY30.\nX25.",
    )]);
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    // The lead-out of a hole is in its slug, which is loose too but is no part.
    let r = go(&[hole(), outline()]).report;
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
}

#[test]
fn a_pierce_on_the_edge_or_in_the_part_is_an_error() {
    let on = cut("X20. Y30.5", "G1 X40.5 F2000.\nY-0.5\nX-0.5\nY30.5\nX20.");
    let r = go(&[on]).report;
    assert_eq!(
        rules(&r),
        ["pierce-on-edge", "no-kerf-offset"],
        "{:?}",
        r.issues
    );
    let inside = cut(
        "X20. Y20.",
        "G1 Y30.5 F2000.\nX40.5\nY-0.5\nX-0.5\nY30.5\nX20.",
    );
    let r = go(&[inside]).report;
    assert_eq!(
        rules(&r),
        ["lead-in-part", "no-kerf-offset"],
        "{:?}",
        r.issues
    );
    // A short lead-in: the hole of the pierce can reach the part.
    let short = cut(
        "X20. Y30.8",
        "G1 Y30.5 F2000.\nX40.5\nY-0.5\nX-0.5\nY30.5\nX20.",
    );
    let r = go(&[short]).report;
    assert_eq!(
        rules(&r),
        ["pierce-near-edge", "no-kerf-offset"],
        "{:?}",
        r.issues
    );
    assert!(r.pass);
}

#[test]
fn a_lead_out_in_the_part_is_an_error() {
    let r = go(&[outline_with("G1 Y35.", "G1 Y20.")]).report;
    assert_eq!(rules(&r), ["lead-out-in-part"], "{:?}", r.issues);
}

#[test]
fn the_kerf_on_the_wrong_side_is_an_error() {
    // G42 on a clockwise outline: the kerf is in the part, which comes out 1 mm smaller a side.
    let r = go(&[outline_with("G41.1", "G42.1")]).report;
    assert_eq!(rules(&r), ["kerf-wrong-side"], "{:?}", r.issues);
    let r = go(&[hole().replace("G3 I-5.", "G2 I-5."), outline()]).report;
    assert_eq!(rules(&r), ["kerf-wrong-side"], "{:?}", r.issues);
}

#[test]
fn rapids_with_the_torch_on_and_feeds_with_it_off_are_errors() {
    let r = go(&[outline_with("X40.\n", "G0 X40.\nG1\n")]).report;
    assert_eq!(rules(&r), ["rapid-with-head-on"], "{:?}", r.issues);
    // No G16: the whole outline is run with the torch off.
    let r = go(&[outline_with("G16\n", "")]).report;
    assert_eq!(
        rules(&r),
        ["no-cut", "feed-with-head-off"],
        "{:?}",
        r.issues
    );
    let r = go(&[outline_with("M205\nG30\n", "")]).report;
    assert_eq!(rules(&r), ["head-on-at-end"], "{:?}", r.issues);
    let r = go(&[outline_with("M205\n", "")]).report;
    assert!(rules(&r).contains(&"rapid-with-head-on"), "{:?}", r.issues);
    let r = go(&[outline_with("X0.\n", "X0. Z-1.\n")]).report;
    assert_eq!(rules(&r), ["head-in-sheet"], "{:?}", r.issues);
}

#[test]
fn a_part_that_the_sheet_cuts_off_is_an_error() {
    let cfg = Config {
        sheet: Some(nc2sc_sheet::field::Sheet {
            min: [5.0, -20.0],
            max: [120.0, 100.0],
        }),
        ..config()
    };
    let r = go_with(&[outline()], &cfg).report;
    assert!(rules(&r).contains(&"off-sheet"), "{:?}", r.issues);
}

#[test]
fn a_closed_path_off_the_sheet_is_an_error() {
    let square = |x: f64| {
        let end = x + 10.0;
        cut(
            &format!("X{x:.1} Y{x:.1}"),
            &format!("G1 X{end:.1} F2000.\nY{end:.1}\nX{x:.1}\nY{x:.1}"),
        )
    };
    let cfg = Config {
        sheet: Some(nc2sc_sheet::field::Sheet {
            min: [0.0, 0.0],
            max: [40.0, 40.0],
        }),
        offset_path: true,
        ..config()
    };
    let r = go_with(&[square(50.0)], &cfg).report;
    assert_eq!(rules(&r), ["off-sheet"], "{:?}", r.issues);
    // The same path twice on the sheet takes nothing the second time: still a warning.
    let r = go_with(&[square(10.0), square(10.0)], &cfg).report;
    assert!(rules(&r).contains(&"cuts-nothing"), "{:?}", r.issues);
    assert!(!rules(&r).contains(&"off-sheet"), "{:?}", r.issues);
}

#[test]
fn a_pierce_with_no_move_in_a_loose_part_is_an_error() {
    let mark = |at: &str| cut(at, "");
    // In the loose part, and with its centre in the kerf but its hole in the part.
    for at in ["X15. Y15.", "X40.2 Y15."] {
        let r = go(&[outline(), mark(at)]).report;
        assert_eq!(rules(&r), ["cut-after-drop"], "{at}: {:?}", r.issues);
    }
    // Before the outline, and beside the part, it is only a mark.
    for cuts in [
        [mark("X15. Y15."), outline()],
        [outline(), mark("X60. Y15.")],
    ] {
        let r = go(&cuts).report;
        assert_eq!(rules(&r), Vec::<&str>::new(), "{cuts:?}\n{:?}", r.issues);
    }
    // In the middle of the kerf, and off the sheet, it marks nothing.
    for at in ["X40.5 Y15.", "X200. Y15."] {
        let r = go(&[outline(), mark(at)]).report;
        assert_eq!(rules(&r), ["cuts-nothing"], "{at}: {:?}", r.issues);
    }
}

#[test]
fn a_closed_path_with_leads_that_leaves_the_sheet_is_an_error() {
    let cfg = Config {
        sheet: Some(nc2sc_sheet::field::Sheet {
            min: [0.0, 0.0],
            max: [50.0, 50.0],
        }),
        offset_path: true,
        ..config()
    };
    let run = |at: &str, blocks: &str| go_with(&[cut(at, blocks)], &cfg).report;
    // The ends of the cut are 5 mm from the outline: only the path between the leads closes.
    let r = run(
        "X20. Y45.",
        "G1 Y40. F2000.\nX55.\nY10.\nX10.\nY40.\nX20.\nX25. Y45.",
    );
    assert_eq!(rules(&r), ["off-sheet"], "{:?}", r.issues);
    // All of it off the sheet, leads too.
    let r = run(
        "X70. Y95.",
        "G1 Y90. F2000.\nX95.\nY60.\nX60.\nY90.\nX70.\nX75. Y95.",
    );
    assert_eq!(rules(&r), ["off-sheet"], "{:?}", r.issues);
    // On the sheet, and with only the lead-in off it, the part is whole.
    for (at, end) in [("X20. Y45.", "X25. Y45."), ("X20. Y55.", "X20.")] {
        let r = run(
            at,
            &format!("G1 Y40. F2000.\nX45.\nY10.\nX10.\nY40.\nX20.\n{end}"),
        );
        assert_eq!(rules(&r), Vec::<&str>::new(), "{at}: {:?}", r.issues);
        assert_eq!(of(&r, Kind::Part).len(), 1);
    }
    // From edge to edge: the sheet is cut in two, and nothing closes.
    let r = run("X-5. Y20.", "G1 X30. F2000.\nY30.\nX55.");
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
}

#[test]
fn the_kerf_offset_does_not_reach_past_g30() {
    let first = "G0 X10. Y10.\nG16\nG41.1 D1.\nG1 X20. F500.\nM205\nG40\nG30\nG0 X40. Y40.\n";
    for (second, length) in [
        ("G15\nG16\nG1 X45.\nM205\n", 5.0),
        // A new offset, and an arc: the head did not come from the first cut.
        ("G16\nG41.1 D1.\nG1 X45.\nM205\nG40\n", 25.25_f64.sqrt()),
        ("G16\nG2 X50. I5. J0.\nM205\n", 5.0 * std::f64::consts::PI),
    ] {
        let r = go(&[format!("{first}{second}")]).report;
        let got = r.cuts[1].length_mm;
        assert!((got - length).abs() < 0.01, "{second}: {got}, not {length}");
        assert!(!rules(&r).contains(&"kerf-offset"), "{:?}", r.issues);
    }
}

#[test]
fn an_offset_that_the_control_refuses_is_an_error() {
    // A lead-in shorter than the offset, a slot narrower than the kerf, G41 on G41, G30 in G41.
    let bad = [
        outline_with("G1 Y30.", "G1 Y35.8\nY30."),
        outline_with("X40.\n", "X25.\nY29.8\nX25.3\nY30.\nX40.\n"),
        outline_with("X40.\n", "X40.\nG41.1 D1.\n"),
        outline_with("G40\n", ""),
        outline_with("G41.1 D1.", "G41.1"),
    ];
    for b in bad {
        let r = go(std::slice::from_ref(&b)).report;
        assert!(rules(&r).contains(&"kerf-offset"), "{b}\n{:?}", r.issues);
    }
}

#[test]
fn what_is_not_read_never_passes() {
    for (block, rule) in [
        ("M3", "not-interpreted"),
        ("G68 R10.", "not-interpreted"),
        ("G92 X0.", "not-interpreted"),
        ("G18", "not-interpreted"),
        ("G10 L2 P1 X1.", "not-interpreted"),
        ("M98 P100", "not-interpreted"),
        ("#1=2", "not-interpreted"),
        ("X1. X2.", "bad-word"),
        ("G1 X", "bad-word"),
        ("G1 A5.", "not-interpreted"),
        ("G55", "work-offsets"),
        ("G16", "head-on-twice"),
        ("G16 X5.", "order-not-known"),
        ("G2 X30. Y30. R1.", "arc"),
        ("G3 X30. Y30. I6. J5.", "arc-radius"),
        ("G1 X1e9", "not-interpreted"),
        ("G1 X30. R2.", "not-interpreted"),
        ("G1 X9999999.", "out-of-range"),
        ("M207", "missing-word"),
    ] {
        let r = go(&[outline_with("X40.\n", &format!("{block}\nX40.\n"))]).report;
        assert!(
            !r.pass && rules(&r).contains(&rule),
            "{block}: {:?}",
            r.issues
        );
    }
}

#[test]
fn a_program_with_no_kerf_no_units_or_no_cut_does_not_pass() {
    let cfg = Config {
        kerf: None,
        ..config()
    };
    let r = go_with(&[cut("X0. Y0.", "G1 X10. F100.")], &cfg).report;
    assert!(rules(&r).contains(&"no-kerf"));
    let r = run("G90\nG0 X0. Y0.\nG16\nG1 X5.\nM205\n", "t", &config()).unwrap();
    assert!(rules(&r.report).contains(&"no-units"));
    for empty in ["", "%\n", "G21\nM30\n"] {
        let r = run(empty, "t", &config()).unwrap().report;
        assert_eq!(rules(&r), ["no-cut"], "{empty:?}");
    }
}

#[test]
fn options_out_of_range_are_refused() {
    let bad = [
        Config {
            thickness: 0.0,
            ..config()
        },
        Config {
            kerf: Some(-1.0),
            ..config()
        },
        Config {
            resolution: Some(0.5),
            ..config()
        },
        Config {
            resolution: Some(1e-7),
            ..config()
        },
        Config {
            sheet: Some(nc2sc_sheet::field::Sheet {
                min: [0.0, 0.0],
                max: [0.0, 5.0],
            }),
            ..config()
        },
        Config {
            control: "haas".into(),
            ..config()
        },
    ];
    for c in bad {
        assert!(run(&program(&[outline()]), "t", &c).is_err(), "{c:?}");
    }
}
