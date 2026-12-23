//! The pieces of a cut sheet: sizes, openings, kerf width, and CamCraft's own plasma programs.
//! Provenance: our own programs, and CamCraft output (tests/fixtures/PROVENANCE.md).

mod common;

use common::*;
use nc2sc_sheet::pieces::Kind;
use nc2sc_sheet::{Config, Report, run, script, svg};

const PI: f64 = std::f64::consts::PI;

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b} within {tol}");
}

#[test]
fn a_part_with_a_hole_has_the_programmed_size() {
    let o = go(&[hole(), outline()]);
    let r = &o.report;
    assert_eq!(rules(r), Vec::<&str>::new(), "{:?}", r.issues);
    assert!(r.pass);
    let (part, scrap, sheet) = (of(r, Kind::Part), of(r, Kind::Scrap), of(r, Kind::Sheet));
    assert_eq!([part.len(), scrap.len(), sheet.len()], [1, 1, 1]);
    near(size(part[0])[0], 40.0, 0.01);
    near(part[0].area_mm2, 1200.0 - PI * 25.0, 1.2);
    assert_eq!(part[0].openings, 1);
    assert_eq!(part[0].freed_by_cut, Some(2));
    assert_eq!(scrap[0].freed_by_cut, Some(1));
    // The corners of the part are sharp: the outline has a point on each.
    for c in [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]] {
        let d = part[0]
            .outer
            .iter()
            .map(|p| (p[0] - c[0]).hypot(p[1] - c[1]))
            .fold(f64::MAX, f64::min);
        assert!(d < 0.02, "{c:?} is {d} from the outline");
    }
    // The skeleton has one opening; the sheet's own corners are exact.
    assert_eq!(sheet[0].openings, 1);
    assert_eq!(sheet[0].box_mm, [[-20.0, -20.0], [120.0, 100.0]]);
    assert_eq!(sheet[0].outer.len(), 4);
    // Nothing is lost: the pieces and the kerf are the sheet.
    let all: f64 = r.pieces.iter().map(|p| p.area_mm2).sum();
    near(all + r.kerf_area_mm2, 140.0 * 120.0, 1e-6);
    // A kerf of 1 mm: its area is the length, less where a lead-out (5 and 3 mm) runs in the kerf
    // of the lead-in.
    let twice = r.cut_length_mm - r.kerf_area_mm2;
    assert!((0.0..8.0).contains(&twice), "{twice}");
}

#[test]
fn without_an_offset_the_part_loses_half_a_kerf_on_each_side() {
    let plain = cut(
        "X20. Y36.",
        "G1 Y30. F2000.\nX40.\nY0.\nX0.\nY30.\nX20.\nG1 Y35.",
    );
    let r = go(std::slice::from_ref(&plain)).report;
    assert_eq!(rules(&r), ["no-kerf-offset"]);
    assert!(r.pass, "a warning is no error");
    let p = of(&r, Kind::Part);
    near(size(p[0])[0], 39.0, 0.01);
    near(size(p[0])[1], 29.0, 0.01);
    let cfg = Config {
        offset_path: true,
        ..config()
    };
    assert_eq!(rules(&go_with(&[plain], &cfg).report), Vec::<&str>::new());
}

#[test]
fn inch_programs_and_incremental_moves_give_the_same_part() {
    let text = "G20 G91 G17 G40\nG30\nG90 G0 X0.7874 Y1.4173\nG91\nG16\nG41.1 D0.03937\nG1 Y-0.2362 F80.\nX0.7874\nY-1.1811\nX-1.5748\nY1.1811\nX0.7874\nG40\nY0.2\nM205\nM30\n";
    let r = run(text, "inch.nc", &config()).unwrap().report;
    assert_eq!(rules(&r), Vec::<&str>::new(), "{:?}", r.issues);
    let p = of(&r, Kind::Part);
    near(size(p[0])[0], 40.0, 0.02);
    near(p[0].area_mm2, 1200.0, 2.0);
}

#[test]
fn the_kerf_comes_from_the_tool_comment_and_the_option_wins() {
    let text = format!("G21\n(T1 TORCH - KERF 2.0)\n{}", program(&[outline()]));
    let mut cfg = Config {
        kerf: None,
        ..config()
    };
    let r = run(&text, "t", &cfg).unwrap().report;
    assert_eq!(r.cuts[0].kerf_mm, 2.0);
    // The offset is for a kerf of 1 mm: the part is half a millimetre smaller on each side.
    assert_eq!(rules(&r), ["kerf-width"]);
    near(size(of(&r, Kind::Part)[0])[0], 39.0, 0.01);
    cfg.kerf = Some(1.0);
    assert_eq!(run(&text, "t", &cfg).unwrap().report.cuts[0].kerf_mm, 1.0);
}

fn fixture(name: &str) -> Report {
    let path = format!(
        "{}/../tests/fixtures/plasma/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let cfg = Config {
        sheet: None,
        kerf: None,
        resolution: None,
        ..config()
    };
    run(&std::fs::read_to_string(path).unwrap(), name, &cfg)
        .unwrap()
        .report
}

/// The same plate twice: CamCraft moved the path itself, or the control does it with G41.1. It has
/// a square part of 12 mm that lies in the scrap of its hole of 38.5 mm.
#[test]
fn camcraft_plates_come_out_in_size_with_both_kinds_of_offset() {
    for name in [
        "plasma_plate_with_holes_mm.nc",
        "plasma_plate_with_holes_control.nc",
    ] {
        let r = fixture(name);
        assert_eq!(rules(&r), ["no-kerf-offset"], "{name}: {:?}", r.issues);
        let parts = of(&r, Kind::Part);
        assert_eq!(parts.len(), 2, "{name}");
        near(size(parts[0])[0], 120.0, 0.02);
        near(size(parts[0])[1], 80.0, 0.08);
        near(parts[0].area_mm2, 7967.9, 1.0);
        assert_eq!(parts[0].openings, 3);
        near(parts[1].area_mm2, 144.0, 0.3);
        assert_eq!(parts[1].freed_by_cut, Some(2));
        assert_eq!(of(&r, Kind::Scrap).len(), 3);
        assert_eq!(r.cuts[0].values["pierce_delay_s"], 0.5);
        assert!(r.cuts[0].values_from_table);
    }
}

#[test]
fn a_pierce_with_no_move_is_a_mark_and_small_holes_pass() {
    let r = fixture("center_punch_before_profile.nc");
    assert_eq!(rules(&r), ["no-kerf-offset"], "{:?}", r.issues);
    let marks = r.issues.iter().filter(|i| i.rule == "mark").count();
    assert_eq!(marks, 2);
    assert_eq!(of(&r, Kind::Part)[0].openings, 3);
}

#[test]
fn the_design_has_a_body_for_each_part_and_the_skeleton() {
    let o = go(&[hole(), outline()]);
    let s = script::script(&o.report);
    let cmds = s["commands"].as_array().unwrap();
    let bodies: Vec<&str> = cmds
        .iter()
        .filter(|c| c["command"] == "solid.extrude")
        .map(|c| c["params"]["body_name"].as_str().unwrap())
        .collect();
    assert_eq!(bodies, ["Part 1", "Sheet 1"]);
    let lines = cmds.iter().filter(|c| c["command"] == "sketch.line");
    assert_eq!(lines.count(), 4);
    assert!(!s["note"].as_str().unwrap().contains("do not trust"));
    let pic = svg::svg(&o);
    assert!(pic.contains("<title>Scrap 1</title>") && pic.ends_with("</svg>\n"));
}
