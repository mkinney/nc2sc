//! The stock guess covers the whole cut: the start of each feed move as well as its end.

use gcode_sim::dexel::Stock;
use gcode_sim::dialect::Dialect;
use gcode_sim::guess::guess_stock;
use gcode_sim::interp::{Options, interpret};
use gcode_sim::tools::parse_table;

fn guess(program: &str) -> Stock {
    guess_with_chords(program, 0.002)
}

fn guess_with_chords(program: &str, chord_mm: f64) -> Stock {
    let o = Options {
        default_units: None,
        chord_mm,
        known_codes: None,
        assumed: Default::default(),
        tools: Default::default(),
    };
    let prog = interpret(program, &Dialect::by_name("linuxcnc").unwrap(), &o);
    let tools = parse_table("T1 flat 6\nT2 flat 10").unwrap();
    guess_stock(&prog, &tools).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_ramp_counts_from_its_start() {
    // The review's program: one ramp from X0 to X100 at feed, after a rapid to its start.
    let s = guess("G21 G90\nT1 M6\nS1000 M3\nG0 X0 Y0 Z0.1\nG1 X100 Z-2 F100\nM30\n");
    assert!(close(s.min[0], -3.0) && close(s.max[0], 103.0), "{s:?}");
    assert!(close(s.min[1], -3.0) && close(s.max[1], 3.0), "{s:?}");
    assert_eq!((s.min[2], s.max[2]), (-2.0, 0.0));
}

#[test]
fn a_ramp_up_counts_its_deep_start() {
    // A rapid down to Z-4 (into the cut), then a feed up and out: the deepest point is the start.
    let s = guess("G21 G90\nT1 M6\nS1000 M3\nG0 X0 Y0 Z-4\nG1 X20 Z0 F100\nM30\n");
    assert_eq!(s.min[2], -4.0, "{s:?}");
    assert!(close(s.min[0], -3.0) && close(s.max[0], 23.0), "{s:?}");
}

#[test]
fn an_arc_counts_from_its_start_and_its_extreme_points() {
    // A rapid to X-10, then a half circle at feed through Y10 to X10: the start, X-10, came at
    // rapid, and the top of the arc, Y10, is neither its start nor its end. Coarse chords (1 mm
    // from the arc) put the first chord's end far from the start.
    let s = guess_with_chords(
        "G21 G90 G17\nT1 M6\nS1000 M3\nG0 X-10 Y0 Z-1\nG2 X10 Y0 I10 J0 F100\nM30\n",
        1.0,
    );
    assert!(close(s.min[0], -13.0) && close(s.max[0], 13.0), "{s:?}");
    assert!(close(s.min[1], -3.0) && close(s.max[1], 13.0), "{s:?}");
}

#[test]
fn the_first_feed_after_a_tool_change_counts_from_its_start() {
    // After the change, Z is not known but X and Y are: the first feed starts at X0.
    let s = guess(
        "G21 G90\nT1 M6\nS1000 M3\nG0 X50 Y0 Z1\nG1 Z-1 F100\nG0 Z5\nG0 X0 Y0\nT2 M6\nS1000 M3\nG1 X50 Z-1 F100\nM30\n",
    );
    assert!(close(s.min[0], -5.0) && close(s.max[0], 55.0), "{s:?}");
}

#[test]
fn a_feed_from_an_unknown_start_counts_only_its_end() {
    // After G28 X and Y are not known; the move is taken to come down at its end.
    let s = guess("G21 G90\nT1 M6\nS1000 M3\nG28\nG1 X40 Y20 Z-1 F100\nM30\n");
    assert!(close(s.min[0], 37.0) && close(s.max[0], 43.0), "{s:?}");
    assert!(close(s.min[1], 17.0) && close(s.max[1], 23.0), "{s:?}");
}
