//! Wire EDM programs in two axes (#28): sizes, the start holes, the order of the passes and what
//! drops. Each rule has a program that is wrong in one way, next to one that is right.
//! Provenance: our own programs, and CamCraft output (tests/fixtures/PROVENANCE.md).

mod wire_common;

use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report, run, wire};
use wire_common::*;

fn fixture(name: &str, control: &str, kerf: Option<f64>) -> Report {
    let root = env!("CARGO_MANIFEST_DIR");
    let path = format!("{root}/../tests/fixtures/wire/{name}");
    let mut cfg = Config {
        control: control.into(),
        sheet: None,
        kerf,
        offset_path: kerf.is_some(),
        ..config()
    };
    cfg.wire.offsets = [(1, 0.165), (2, 0.145), (3, 0.135)].into();
    if control == "sodick-ln2w" {
        cfg.wire.units = Some(gcode_sim::issue::Units::Mm);
    }
    let text = std::fs::read_to_string(path).unwrap();
    run(&text, name, &cfg).unwrap().report
}

#[test]
fn camcraft_punches_and_dies_come_out_in_size() {
    let mark = "sodick-mark25";
    let punch = fixture("wire_slug_punch.nc", mark, Some(0.33));
    clean(&punch);
    let p = pieces(&punch, Kind::Part);
    near(size(p[0])[0], 40.0, 0.01);
    near(size(p[0])[1], 20.0, 0.01);
    assert!(pieces(&punch, Kind::Scrap).is_empty());

    let fillet = fixture("wire_dxf_punch_fillet.nc", mark, Some(0.33));
    clean(&fillet);
    near(pieces(&fillet, Kind::Part)[0].area_mm2, 298.07, 0.2);

    // The start hole is in the piece that falls out: a slug, also the sliver between two leads.
    for (name, slugs) in [
        ("wire_dxf_die_circle.nc", 1),
        ("wire_dxf_die_circle_arc_lead.nc", 2),
    ] {
        let r = fixture(name, mark, Some(0.33));
        clean(&r);
        assert!(pieces(&r, Kind::Part).is_empty(), "{name}");
        assert_eq!(pieces(&r, Kind::Scrap).len(), slugs, "{name}");
        let hole = &pieces(&r, Kind::Sheet)[0].holes[0];
        let wide = |k: usize| {
            let v = hole.iter().map(|p| p[k]);
            v.clone().fold(f64::MIN, f64::max) - v.fold(f64::MAX, f64::min)
        };
        near(wide(0), 10.0, 0.01);
        near(wide(1), 10.0, 0.01);
    }
}

#[test]
fn camcraft_gives_the_same_opening_with_and_without_the_controls_offset() {
    let ln = "sodick-ln2w";
    let moved = fixture("edm_test_2axis.nc", ln, Some(0.33));
    let offset = fixture("edm_test_2axis_offset.nc", ln, None);
    for r in [&moved, &offset] {
        assert_eq!(errors(r), Vec::<&str>::new(), "{:?}", r.issues);
        // T94 is in the facts of the other Sodick control only. The path goes through three round
        // openings: the slug of the first one is loose while the wire cuts the others.
        assert_eq!(warnings(r), ["other-control", "slug-drop"]);
        assert_eq!(pieces(r, Kind::Scrap).len(), 3);
        assert!(pieces(r, Kind::Part).is_empty());
    }
    let open = |r: &Report| pieces(r, Kind::Sheet)[0].area_mm2;
    let block = |r: &Report| {
        let s = r.sheet_mm;
        (s.max[0] - s.min[0]) * (s.max[1] - s.min[1]) - open(r)
    };
    near(block(&moved), block(&offset), 0.1);
}

#[test]
fn skims_of_an_opening_are_right_and_the_slug_needs_a_stop() {
    let r = fixture("edm_test_square_offset.nc", "sodick-ln2w", None);
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["other-control", "slug-drop"]);
    assert_eq!(r.cuts.len(), 3);
    near(r.cuts[1].kerf_mm, 0.29, 1e-9);
    assert_eq!(r.cuts[2].values["condition"], 903.0);
}

#[test]
fn skims_of_a_punch_that_dropped_are_an_error() {
    let mut cfg = Config {
        sheet: None,
        offset_path: true,
        ..config()
    };
    cfg.wire.kerfs = [(1, 0.33), (2, 0.29), (903, 0.27)].into();
    let root = env!("CARGO_MANIFEST_DIR");
    let path = format!("{root}/../tests/fixtures/wire/wire_slug_punch_passes.nc");
    let text = std::fs::read_to_string(path).unwrap();
    let r = run(&text, "passes", &cfg).unwrap().report;
    assert_eq!(errors(&r), ["cut-after-drop"; 2], "{:?}", r.issues);

    let skim = |stop: &str| {
        let rest = punch_pass("H002");
        go(&format!("{}{stop}C002\n{rest}", punch()))
    };
    assert_eq!(errors(&skim("")), ["cut-after-drop"]);
    // At a stop the operator can fix the punch.
    let held = skim("M00\n");
    assert_eq!(errors(&held), Vec::<&str>::new(), "{:?}", held.issues);
    assert_eq!(warnings(&held), ["cut-after-drop"]);
    // The flag switches M01 off.
    assert_eq!(errors(&skim("FLAG2D0\nM01\n")), ["cut-after-drop"]);
}

/// The rough pass stops 3 mm before its start, the skim goes back on it, and the last pass cuts
/// the rest.
#[test]
fn a_tab_that_is_cut_last_is_right() {
    let rough = "G00 X-5. Y10.\nT91\nC001\nG41 H001\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY7.\n";
    let skim = "G40 X-1.\nC002\nG42 H002\nG01 X0. Y7.\nY0.\nX20.\nY20.\nX0.\nY10.\nG40 X-5.\n";
    let last = "M01\nC001\nG42 H001\nG01 X0. Y10.\nY7.\nG40 X-1.\n";
    let r = go(&format!("{rough}{skim}{last}"));
    clean(&r);
    let p = pieces(&r, Kind::Part);
    // Two passes start at one point from two sides: a nib of 0.02 mm stays between them.
    near(size(p[0])[0], 20.0, 0.03);
    near(p[0].area_mm2, 400.0, 0.5);
    assert_eq!(p[0].freed_by_cut, Some(3));
    // The same with a new wire for the last pass, threaded where the kerf is: no new start hole.
    let r = go(&format!("{rough}{skim}T90\nT91\n{last}"));
    clean(&r);
    let tab = r.issues.iter().find(|i| i.rule == "tab").unwrap();
    assert!(tab.text.contains("pass 3 cuts it free"), "{}", tab.text);
    // Without the last pass the punch stays on its tab.
    let r = go(&format!("{rough}{skim}"));
    assert!(pieces(&r, Kind::Part).is_empty());
    assert_eq!(warnings(&r), ["open-cut"], "{:?}", r.issues);
    // The leads of the rough pass and a cut between them let the waste go that the tab hangs on,
    // so the punch is loose before the tab is cut.
    let back = "G40 X-5.\nG01 Y10.\nM01\nG42 H001\nG01 X0. Y10.\nY7.\nG40 X-1.\n";
    let r = go(&format!("{rough}{back}"));
    assert_eq!(errors(&r), ["cut-after-drop"], "{:?}", r.issues);
}

/// The path goes 3 mm past its start, so the wedge between its leads comes loose too.
#[test]
fn the_waste_between_two_leads_is_no_part() {
    let past = "G01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY13.\nX-5. Y10.\n";
    let start = "G00 X-5. Y10.\nT91\nC001\n";
    let offset = past.replace("X-5.", "G40 X-5.");
    let mut cfg = config();
    let with = go(&format!("{start}G41 H001\n{offset}"));
    cfg.kerf = Some(0.4);
    cfg.offset_path = true;
    let moved = go_with(&format!("{start}{past}"), &cfg);
    for r in [with, moved] {
        clean(&r);
        assert_eq!(pieces(&r, Kind::Part).len(), 1);
        assert_eq!(pieces(&r, Kind::Scrap).len(), 1);
        assert!(pieces(&r, Kind::Part)[0].area_mm2 > 380.0);
    }
}

#[test]
fn the_offset_on_the_wrong_side_is_an_error() {
    clean(&go(&opening(0.0, "G41")));
    assert_eq!(errors(&go(&opening(0.0, "G42"))), ["kerf-wrong-side"]);
    clean(&go(&punch()));
    let wrong = punch().replace("G41", "G42");
    assert_eq!(errors(&go(&wrong)), ["kerf-wrong-side"]);
}

#[test]
fn an_opening_in_a_punch_comes_before_its_outline() {
    let hole = opening(10.0, "G41").replace("Y0.", "Y10.");
    let hole = hole.replace("Y5.", "Y15.").replace("Y-5.", "Y5.");
    let r = go(&format!("{hole}T90\nM00\n{}", punch()));
    clean(&r);
    let p = pieces(&r, Kind::Part);
    near(p[0].area_mm2, 300.0, 0.5);
    assert_eq!((p[0].openings, pieces(&r, Kind::Scrap).len()), (1, 1));
    let r = go(&format!("{}T90\nM00\n{hole}", punch()));
    assert_eq!(errors(&r), ["cut-after-drop"], "{:?}", r.issues);
}

#[test]
fn a_slug_that_stays_is_a_warning_and_a_threaded_wire_does_not_jump() {
    let two = |between: &str| {
        let (a, b) = (opening(0.0, "G41"), opening(20.0, "G41"));
        format!("{a}{between}{b}")
    };
    clean(&go(&two("T90\nM00\n")));
    assert_eq!(warnings(&go(&two("T90\n"))), ["slug-drop"]);
    // No T90: the wire goes through the work from one opening to the next.
    let r = go(&two("M00\n"));
    assert_eq!(errors(&r), ["rapid-with-wire"], "{:?}", r.issues);
    let open = Config {
        sheet: None,
        ..config()
    };
    let r = go_with(&two("M00\n"), &open);
    assert_eq!(warnings(&r), ["rapid-with-wire"], "{:?}", r.issues);
    // The wire was cut, and nothing threads it again.
    let r = go(&two("T90\nM00\n").replace(
        "Y0.\nT91\nC001\nG41 H001\nG01 X25",
        "Y0.\nG41 H001\nG01 X25",
    ));
    assert_eq!(errors(&r), ["no-wire"], "{:?}", r.issues);
}

#[test]
fn a_path_that_does_not_close_lets_nothing_go() {
    let text =
        "G00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY-1.\nG40 X4.9\n";
    let r = go(text);
    assert_eq!(errors(&r), ["not-closed"], "{:?}", r.issues);
    let r = go("G00 X0. Y0.\nT91\nC001\nG41 H001\nG01 X5. Y0.\nY5.\nX-5.\nG40 X-5.5\n");
    assert_eq!(warnings(&r), ["open-cut"], "{:?}", r.issues);
}

#[test]
fn a_cut_from_edge_to_edge_says_that_the_drop_is_not_known() {
    let r = go("G00 X-22. Y0.\nT91\nC001\nG41 H001\nG01 X-20. Y0.\nX41.\nG40 X43.\n");
    assert_eq!(errors(&r), Vec::<&str>::new(), "{:?}", r.issues);
    assert_eq!(warnings(&r), ["cut-in-two"]);
    assert_eq!(pieces(&r, Kind::Sheet).len(), 2);
}

#[test]
fn a_contour_past_the_edge_and_a_block_in_the_wrong_place_are_told() {
    let small = |min: [f64; 2], max: [f64; 2]| Config {
        sheet: Some(nc2sc_sheet::field::Sheet { min, max }),
        ..config()
    };
    // The wire comes in from the edge: right.
    clean(&go_with(&punch(), &small([-3.0, -3.0], [40.0, 40.0])));
    let r = go_with(&punch(), &small([-10.0, -10.0], [15.0, 40.0]));
    assert!(errors(&r).contains(&"off-sheet"), "{:?}", r.issues);
    let r = go_with(&punch(), &small([50.0, 50.0], [60.0, 60.0]));
    assert_eq!(warnings(&r), ["cuts-nothing"], "{:?}", r.issues);
}

#[test]
fn start_holes_are_listed_and_one_on_the_contour_is_an_error() {
    let r = go(&opening(0.0, "G41"));
    let hole = r.issues.iter().find(|i| i.rule == "start-hole").unwrap();
    assert!(hole.text.contains("X0.000 Y0.000"), "{}", hole.text);
    let mut cfg = config();
    cfg.kerf = Some(0.4);
    cfg.offset_path = true;
    let r = go_with(
        "G00 X5. Y0.\nT91\nC001\nG01 Y5.\nX-5.\nY-5.\nX5.\nY0.\n",
        &cfg,
    );
    assert_eq!(errors(&r), ["start-on-edge"], "{:?}", r.issues);
    // The lead-out goes on into the part.
    let r = go(&opening(0.0, "G41").replace("G40 X0.", "G40 X12."));
    assert_eq!(errors(&r), ["lead-out-in-part"], "{:?}", r.issues);
}

#[test]
fn skims_go_from_the_large_offset_to_the_small_one() {
    let two = |a: &str, b: &str| {
        let pass = |h: &str| format!("G41 {h}\nG01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nG40 X0.\n");
        go(&format!(
            "G00 X0. Y0.\nT91\nC001\n{}M00\n{}",
            pass(a),
            pass(b)
        ))
    };
    clean(&two("H001", "H002"));
    clean(&two("H002", "H002"));
    assert_eq!(warnings(&two("H002", "H001")), ["skim-order"]);
}

#[test]
fn a_path_with_no_offset_and_one_width_for_two_conditions_are_warnings() {
    let mut cfg = config();
    cfg.kerf = Some(0.4);
    let pass = "G01 X5. Y0.\nY5.\nX-5.\nY-5.\nX5.\nY0.\nX0.\n";
    let two = format!("G00 X0. Y0.\nT91\nC001\n{pass}M00\nC002\n{pass}");
    let r = go_with(&two, &cfg);
    assert_eq!(
        warnings(&r),
        ["no-kerf-offset", "kerf-width"],
        "{:?}",
        r.issues
    );
    cfg.wire.kerfs = [(1, 0.4), (2, 0.36)].into();
    cfg.offset_path = true;
    clean(&go_with(&two, &cfg));
}

#[test]
fn a_kerf_wider_than_the_offset_allows_is_a_warning() {
    let with = |kerf: f64| {
        let mut cfg = config();
        cfg.wire.kerfs = [(1, kerf)].into();
        warnings(&go_with(&opening(0.0, "G41"), &cfg))
    };
    assert_eq!(with(0.5), ["kerf-width"]);
    // Right, and stock for a later pass.
    assert_eq!(with(0.4), Vec::<&str>::new());
    assert_eq!(with(0.36), Vec::<&str>::new());
}

#[test]
fn the_options_of_a_wire_are_read_with_care() {
    let list = |t: &str| wire::Options::list("--offset", 'H', t);
    assert_eq!(
        list("H001=0.2, h2=-0.1").unwrap(),
        [(1, 0.2), (2, -0.1)].into()
    );
    for bad in [
        "",
        "H1",
        "H1=",
        "H1=x",
        "C1=0.2",
        "H1=0.2,H001=0.3",
        "H1=inf",
        "H=1",
    ] {
        assert!(list(bad).is_err(), "{bad}");
    }
    assert!(wire::Options::list("--kerf", 'C', "C1=0").is_err());
    let cfg = Config {
        control: "tormach-plasma".into(),
        ..config()
    };
    assert!(run("G21\n", "p", &cfg).is_err());
}
