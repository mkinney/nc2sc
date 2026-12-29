//! A chamfer tool with a flat tip (#208). The programs and the heights are worked out by hand here.

mod common;

use common::{config, h};
use gcode_sim::{Outcome, run, tools};

fn cut(tool: &str, body: &str) -> Outcome {
    let mut cfg = config("haas");
    cfg.tools = tools::parse_table(tool).unwrap();
    let program = format!("G21 G90 G17 G54\nT1 M6\nS5000 M3\nG0 X-5. Y0.\nG0 Z5.\n{body}M30\n");
    run(&program, "tip.nc", None, &cfg).unwrap()
}

/// Two lines along X, 0.8 mm apart and 0.5 mm deep.
const LINES: &str = "G1 Z-0.5 F100.\nG1 X5.\nG1 Y0.8\nG1 X-5.\nG0 Z5.\n";

#[test]
fn a_flat_tip_leaves_no_ridge_where_a_sharp_one_does() {
    let sharp = cut("units mm\n1 chamfer 6 angle=90\n", LINES);
    let flat = cut("units mm\n1 chamfer 6 angle=90 tip=1\n", LINES);
    // In the middle between the lines, 0.4 mm from each: the sharp cone is 0.4 mm higher there.
    let between = |o: &Outcome| h(&o.dexel, 0.0, 0.4);
    assert!((between(&sharp) + 0.1).abs() < 0.06, "{}", between(&sharp));
    assert!((between(&flat) + 0.5).abs() < 1e-9, "{}", between(&flat));
    // Beside the lines the cone starts at the edge of the flat: 0.8 mm out it is 0.3 mm up.
    let beside = h(&flat.dexel, 0.0, -0.8);
    assert!((beside + 0.2).abs() < 0.06, "{beside}");
}

#[test]
fn a_tip_of_zero_is_a_sharp_tool() {
    let sharp = cut("units mm\n1 chamfer 6 angle=90\n", LINES);
    let zero = cut("units mm\n1 chamfer 6 angle=90 tip=0\n", LINES);
    assert_eq!(sharp.dexel.h, zero.dexel.h);
}
