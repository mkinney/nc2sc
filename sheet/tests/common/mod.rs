//! Small programs for the tests, written by us, and what a run says about them.
//! Provenance: our own code.
#![allow(dead_code)]

use gcode_sim::issue::Severity;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::pieces::{Kind, Piece};
use nc2sc_sheet::{Config, Outcome, Report, run};

pub fn config() -> Config {
    Config {
        control: "tormach-plasma".into(),
        sheet: Some(Sheet {
            min: [-20.0, -20.0],
            max: [120.0, 100.0],
        }),
        thickness: 3.0,
        kerf: Some(1.0),
        resolution: Some(0.1),
        offset_path: false,
        wire: Default::default(),
        process: Default::default(),
    }
}

/// A cut from the pierce `at`: `G0` there, torch on, the blocks, torch off.
pub fn cut(at: &str, blocks: &str) -> String {
    format!("G0 {at}\nG15\nG16\n{blocks}\nM205\nG30\n")
}

pub fn program(cuts: &[String]) -> String {
    format!("G21 G90 G17 G40\nG54\nG30\n{}M30\n", cuts.concat())
}

pub fn go(cuts: &[String]) -> Outcome {
    go_with(cuts, &config())
}

pub fn go_with(cuts: &[String], cfg: &Config) -> Outcome {
    run(&program(cuts), "test.nc", cfg).unwrap()
}

/// The rules of the errors and warnings, in the order of the report.
pub fn rules(r: &Report) -> Vec<&'static str> {
    r.issues
        .iter()
        .filter(|i| i.severity != Severity::Note)
        .map(|i| i.rule)
        .collect()
}

pub fn of(r: &Report, k: Kind) -> Vec<&Piece> {
    r.pieces.iter().filter(|p| p.kind == k).collect()
}

/// Width and height of a piece (mm).
pub fn size(p: &Piece) -> [f64; 2] {
    [0, 1].map(|k| p.box_mm[1][k] - p.box_mm[0][k])
}

/// A part of 40 by 30 mm at X0 Y0, the kerf left of the path (G41, clockwise), lead-in and
/// lead-out in the skeleton.
pub fn outline() -> String {
    cut(
        "X20. Y36.",
        "G41.1 D1.\nG1 Y30. F2000.\nX40.\nY0.\nX0.\nY30.\nX20.\nG40\nG1 Y35.",
    )
}

/// A hole of 10 mm at X20 Y15, the kerf in the hole (G41, counterclockwise).
pub fn hole() -> String {
    cut(
        "X20. Y15.",
        "G41.1 D1.\nG1 X25. F2000.\nG3 I-5. J0.\nG40\nG1 X22.",
    )
}
