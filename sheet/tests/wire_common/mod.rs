//! Small wire EDM programs for the tests, written by us, and what a run says about them.
//! Provenance: our own code.
#![allow(dead_code)]

use gcode_sim::issue::{Severity, Units};
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::{Kind, Piece};
use nc2sc_sheet::{Config, Report, run, wire};

/// A block of 60 by 60 mm, and a wire that takes 0.4, 0.36 and 0.34 mm.
pub fn config() -> Config {
    Config {
        control: "sodick-mark25".into(),
        sheet: Some(Sheet {
            min: [-20.0, -20.0],
            max: [40.0, 40.0],
        }),
        thickness: 20.0,
        kerf: None,
        resolution: None,
        offset_path: false,
        wire: wire::Options {
            offsets: [(0, 0.0), (1, 0.2), (2, 0.18), (3, 0.17)].into(),
            ..Default::default()
        },
        process: Default::default(),
    }
}

pub fn go_with(blocks: &str, cfg: &Config) -> Report {
    let text = format!("G21 G90\nG54\n{blocks}T90\nM02\n");
    run(&text, "wire.nc", cfg).unwrap().report
}

pub fn go(blocks: &str) -> Report {
    go_with(blocks, &config())
}

/// The rules of the issues of one severity.
pub fn of(r: &Report, s: Severity) -> Vec<&'static str> {
    let all = r.issues.iter().filter(|i| i.severity == s);
    all.map(|i| i.rule).collect()
}

pub fn errors(r: &Report) -> Vec<&'static str> {
    of(r, Severity::Error)
}

pub fn warnings(r: &Report) -> Vec<&'static str> {
    of(r, Severity::Warning)
}

/// No error and no warning.
pub fn clean(r: &Report) {
    assert_eq!((errors(r), warnings(r)), (vec![], vec![]), "{:?}", r.issues);
    assert!(r.pass);
}

pub fn pieces(r: &Report, k: Kind) -> Vec<&Piece> {
    r.pieces.iter().filter(|p| p.kind == k).collect()
}

pub fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b} within {tol}");
}

pub fn size(p: &Piece) -> [f64; 2] {
    [0, 1].map(|k| p.box_mm[1][k] - p.box_mm[0][k])
}

/// An opening of 10 by 10 mm round X`x` Y0, from a start hole in its middle; `side` is G41 or G42.
pub fn opening(x: f64, side: &str) -> String {
    let (l, r) = (x - 5.0, x + 5.0);
    format!(
        "G00 X{x}. Y0.\nT91\nC001\n{side} H001\nG01 X{r}. Y0.\nY5.\nX{l}.\nY-5.\nX{r}.\nY0.\nG40 X{x}.\n"
    )
}

/// A punch of 20 by 20 mm at X0 Y0, clockwise, from a start hole at X-5 Y10.
pub fn punch() -> String {
    format!("G00 X-5. Y10.\nT91\nC001\n{}", punch_pass("H001"))
}

pub fn punch_pass(h: &str) -> String {
    format!("G41 {h}\nG01 X0. Y10.\nY20.\nX20.\nY0.\nX0.\nY10.\nG40 X-5.\n")
}

pub fn inch() -> Config {
    let mut cfg = config();
    cfg.control = "sodick-ln2w".into();
    cfg.wire.units = Some(Units::Inch);
    cfg
}
