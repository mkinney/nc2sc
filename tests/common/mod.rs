//! Helpers for the synthetic-program tests: a config, a tool table and a box model.
#![allow(dead_code)]

pub mod bar;
pub mod okuma;

use gcode_sim::dexel::Dexel;
use gcode_sim::model::{Model, V};
use gcode_sim::{Config, Outcome, StockSpec, tools};

pub const TABLE: &str =
    "units mm\n1 flat 6\n2 ball 6\n3 bull 10 r=1\n4 drill 5 angle=118\n5 flat 10\n";

pub fn config(control: &str) -> Config {
    Config {
        control: control.into(),
        stock: StockSpec::Size([40.0, 40.0, 10.0]),
        resolution: 0.1,
        tools: tools::parse_table(TABLE).unwrap(),
        units: None,
        facts_dir: None,
        tolerance: 0.05,
        chord: 0.002,
        other_setup: Vec::new(),
        travel: None,
        assumed: Default::default(),
    }
}

pub fn run(control: &str, program: &str, model: Option<&Model>) -> Outcome {
    gcode_sim::run(program, "test.nc", model, &config(control)).unwrap()
}

/// The material top at (x, y).
pub fn h(d: &Dexel, x: f64, y: f64) -> f64 {
    let i = ((x - d.x0) / d.cell).floor() as usize;
    let j = ((y - d.y0) / d.cell).floor() as usize;
    d.h[j * d.nx + i]
}

pub fn rules(o: &Outcome) -> Vec<(&'static str, usize)> {
    o.report.issues.iter().map(|i| (i.rule, i.line)).collect()
}

/// A closed axis-aligned box as 12 triangles.
pub fn block(min: V, max: V) -> Model {
    let c = |i: usize| {
        [
            if i & 1 == 0 { min[0] } else { max[0] },
            if i & 2 == 0 { min[1] } else { max[1] },
            if i & 4 == 0 { min[2] } else { max[2] },
        ]
    };
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut tris = Vec::new();
    for q in quads {
        tris.push([c(q[0]), c(q[1]), c(q[2])]);
        tris.push([c(q[0]), c(q[2]), c(q[3])]);
    }
    Model::new(tris).unwrap()
}

/// A raster facing of the whole 40 x 40 stock at `z` with T5 (10 mm flat), 6 mm step.
pub fn facing(z: f64) -> String {
    let mut s = String::from("G21 G90 G17\nT5 M6\nS5000 M3\nG0 Z5\nG0 X-26 Y-23\n");
    s.push_str(&format!("G1 Z{z} F500\n"));
    let mut y = -23.0;
    let mut right = true;
    while y <= 23.0 {
        let x = if right { 26 } else { -26 };
        s.push_str(&format!("G1 X{x} Y{y}\n"));
        y += 6.0;
        if y <= 23.0 {
            s.push_str(&format!("G1 Y{y}\n"));
        }
        right = !right;
    }
    s.push_str("G0 Z5\n");
    s
}

/// A closed box from `min` to `max` as ASCII STL.
pub fn box_stl(min: V, max: V) -> String {
    let mut s = String::from("solid box\n");
    for t in block(min, max).tris {
        s.push_str("facet normal 0 0 0\nouter loop\n");
        for [x, y, z] in t {
            s.push_str(&format!("vertex {x} {y} {z}\n"));
        }
        s.push_str("endloop\nendfacet\n");
    }
    s.push_str("endsolid box\n");
    s
}
