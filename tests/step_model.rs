//! A STEP model is meshed finely enough to judge round walls at the run's tolerance: a correct
//! bore and outside round pass, and a gouge between two facets is found (CamCraftLabs#668).
//! Part: data/machinability/parts/thin_tube.step, a 60 x 40 x 8 mm plate with a tube on it, 16 mm
//! outside, 15 mm bore through, top at Z28.

mod common;

use common::config;
use gcode_sim::dexel::Stock;
use gcode_sim::model::{Model, read_step, step_deflection};
use gcode_sim::{Outcome, StockSpec};

fn tube(deflection: f64) -> Model {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/machinability/parts/thin_tube.step"
    );
    read_step(&std::fs::read_to_string(path).unwrap(), deflection).unwrap()
}

/// A full circle of T1 (6 mm flat) about X0 Y0 at radius `r`, down to `z`.
fn circle(r: f64, z: f64) -> String {
    format!("G0 X{r} Y0\nG1 Z{z} F300\nG3 X{r} Y0 I-{r} J0\nG0 Z30\n")
}

/// The bore (`extra` mm too large in radius) and the outside round, then `tail`.
fn program(extra: f64, tail: &str) -> String {
    let mut p = String::from("G21 G90 G17\nT1 M6\nS5000 M3\nG0 Z30\n");
    p.push_str(&circle(2.5, 0.0));
    p.push_str(&circle(4.5 + extra, 0.0));
    for r in [36.0, 31.0, 26.0, 21.0, 16.0, 11.0] {
        p.push_str(&circle(r, 8.0));
    }
    p.push_str(tail);
    p
}

fn run(program: &str, model: &Model, tol: f64) -> Outcome {
    let mut cfg = config("linuxcnc");
    cfg.tolerance = tol;
    cfg.stock = StockSpec::Box(Stock {
        min: [-30.0, -20.0, 0.0],
        max: [30.0, 20.0, 28.0],
    });
    gcode_sim::run(program, "tube.nc", Some(model), &cfg).unwrap()
}

#[test]
fn a_correct_bore_and_outside_round_pass() {
    let p = program(0.0, "");
    let o = run(&p, &tube(step_deflection(0.05)), 0.05);
    let d = o.deviation.as_ref().unwrap();
    assert!(d.pass && o.report.pass, "{d:?} {:?}", o.report.issues);
    // The mesh is within 0.005 mm of the part and the program's arcs within 0.002 mm.
    assert!(d.max_overcut.amount_mm < 0.008, "{:?}", d.max_overcut);
    assert!(d.max_undercut.amount_mm < 0.008, "{:?}", d.max_undercut);
    // The default mesh of the web pages fails the same correct program.
    let coarse = run(&p, &tube(0.1), 0.05);
    assert!(!coarse.report.pass);
}

#[test]
fn a_bore_cut_too_large_fails() {
    let o = run(&program(0.1, ""), &tube(step_deflection(0.05)), 0.05);
    let d = o.deviation.as_ref().unwrap();
    assert!(!d.pass);
    let got = d.max_overcut.amount_mm;
    assert!((0.08..0.108).contains(&got), "{got}");
}

#[test]
fn a_gouge_between_two_coarse_facets_is_found() {
    // The default mesh has 21 facets round the tube, the first from 0 to 0.30 rad, with its
    // middle 0.09 mm inside the round. A plunge 0.17 mm into the wall there:
    let (r, a) = (11.0 - 0.17, 0.15_f64);
    let (x, y) = (r * a.cos(), r * a.sin());
    let p = program(0.0, &format!("G0 X{x:.4} Y{y:.4}\nG1 Z8 F100\nG0 Z30\n"));
    let coarse = run(&p, &tube(0.1), 0.1);
    assert!(coarse.report.pass, "the coarse mesh hides the gouge");
    let o = run(&p, &tube(step_deflection(0.1)), 0.1);
    let d = o.deviation.as_ref().unwrap();
    assert!(!d.pass);
    let got = d.max_overcut.amount_mm;
    assert!((0.1..0.18).contains(&got), "{got}");
}

#[test]
fn a_deflection_that_is_no_length_is_refused() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let e = read_step("ISO-10303-21;", bad).unwrap_err();
        assert!(e.contains("deflection"), "{e}");
    }
}
