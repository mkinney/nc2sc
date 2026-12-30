//! What the tests of the design's size share: SolidCraft's own count of the memory that updating a
//! design takes, and programs at the converter's limit of moves.
//! Provenance: our own code and programs; the count follows SolidCraft's `crates/doc/src/json_budget.rs`
//! (MIT OR Apache-2.0), v0.68.0 to v0.71.0.
#![allow(dead_code)]

use nc2sc_convert::{Cut, MemoryHost, cut, options};
use serde_json::Value;

/// The memory (bytes) that SolidCraft counts for `v` when it updates a design of an older format: 32
/// for each place of a list, whose room doubles from 4, and 640 for the first and 96 for each other
/// key of an object, with the text of the keys and strings.
pub fn memory(v: &Value) -> usize {
    match v {
        Value::String(s) => s.len(),
        Value::Array(a) if a.is_empty() => 0,
        Value::Array(a) => {
            32 * a.len().next_power_of_two().max(4) + a.iter().map(memory).sum::<usize>()
        }
        Value::Object(o) => {
            let keys: usize = o.keys().map(|k| 96 + k.len()).sum();
            keys + if o.is_empty() { 0 } else { 640 - 96 } + o.values().map(memory).sum::<usize>()
        }
        _ => 0,
    }
}

pub fn mib(bytes: usize) -> f64 {
    bytes as f64 / f64::from(1 << 20)
}

/// The program `text` cut with `params`, its design, and the design's size as text.
pub fn design(text: &str, params: Value) -> (Cut, Value, usize) {
    let opts = options::parse(&params).unwrap();
    let mut host = MemoryHost::default();
    let done = cut(text, "a.nc", &opts, &mut host).unwrap();
    done.write_design(&mut host).unwrap();
    let design = serde_json::from_slice(&host.design).unwrap();
    (done, design, host.design.len())
}

/// The program of plugin/ci/surface.sh: a ball nose over a wavy surface, `rows` rows of 600 points.
pub fn surface(rows: u32) -> String {
    let mut p = String::from(
        "G21 G90 G17\nG54\nT1 M6\nS12000 M3\nG0 X-54. Y-50.\nG43 Z10. H1\nG1 Z-3. F1000.\n",
    );
    for row in 0..rows {
        let y = -50.0 + f64::from(row) * 100.0 / f64::from(rows);
        for k in 0..600 {
            let k = if row % 2 == 1 { 599 - k } else { k };
            let x = -54.0 + f64::from(k) * 108.0 / 599.0;
            let z = -3.0 + 2.0 * (x / 8.0_f64).sin() * (y / 8.0_f64).cos();
            p += &format!("G1 X{x:.3} Y{y:.3} Z{z:.3}\n");
        }
    }
    p + "G0 Z10.\nM5\nM30\n"
}

/// The program of plugin/ci/pecks.sh: 250,000 short strokes of four moves each, which is 1,000,000
/// moves, the converter's limit, in as many pieces as they can make.
pub fn pecks(strokes: u32) -> String {
    let mut p = String::from("G21 G90 G17\nG54\nT1 M6\nS12000 M3\nG43 H1\n");
    for k in 0..strokes {
        let (x, y) = (
            f64::from(k % 500) * 0.2 - 50.0,
            f64::from(k / 500) * 0.2 - 50.0,
        );
        p += &format!("G0 X{x:.1} Y{y:.1}\nG0 Z1.\nG1 Z-1. F500.\nG0 Z2.\n");
    }
    p + "G0 Z3.\nM5\nM30\n"
}
