//! A run that hands its moves to the simulation as they are made (#19) gives what a run with the list
//! of all moves gives: the stock, the report, the operations and the time.
//! Provenance: our own programs; the surface is a formula of ours.

mod common;

use std::fmt::Write as _;

use common::{block, config, facing};
use gcode_sim::cycle_time::{Machine, cycle_time, cycle_time_in};
use gcode_sim::fixture::Fixture;
use gcode_sim::model::Model;
use gcode_sim::moves::Moves;
use gcode_sim::operations::{operations, operations_in};
use gcode_sim::{Config, run_streamed, run_with_fixtures, tools};

/// Runs `text` both ways, compares all that a user can see, and gives the number of moves and errors.
fn same(text: &str, cfg: &Config, model: Option<&Model>, fixtures: &[Fixture]) -> (usize, usize) {
    let name = &cfg.control;
    let list = run_with_fixtures(text, "t.nc", model, cfg, fixtures).unwrap();
    let (made, again) = run_streamed(text, "t.nc", model, cfg, fixtures, 0).unwrap();
    assert!(made.program.moves.is_empty(), "{name}: moves are kept");
    let moves = Moves::Again(&again);
    assert_eq!(moves.len(), list.program.moves.len(), "{name}");
    // To the last bit: the same steps in the same order.
    let bits = |h: &[f64]| h.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    assert!(bits(&list.dexel.h) == bits(&made.dexel.h), "{name}: stock");
    assert!(list.dexel.line == made.dexel.line, "{name}: lines");
    let json = |r| serde_json::to_string_pretty(r).unwrap();
    assert_eq!(json(&list.report), json(&made.report), "{name}");
    assert!(list.report.run.met == made.report.run.met, "{name}: met");
    let ops = operations(text, &list.program, usize::MAX);
    let ops_made = operations_in(text, &made.program, &moves, usize::MAX);
    assert_eq!(format!("{ops:?}"), format!("{ops_made:?}"), "{name}");
    let (m, errors) = (Machine::default(), list.report.errors);
    let time = cycle_time(&list.program, &list.report.run.met, &ops.0, &m, errors);
    let met = &made.report.run.met;
    let time_made = cycle_time_in((&made.program, &moves), met, &ops_made.0, &m, errors);
    assert_eq!(time, time_made, "{name}");
    (moves.len(), errors)
}

/// A wavy surface under a 6 mm ball, `rows` rows of `points` moves.
fn surface(rows: u32, points: u32) -> String {
    let mut p =
        String::from("G21 G90 G17 G40 G49 G80 G94\nT2 M6\nS8000 M3\nG0 X-18. Y-18.\nG0 Z5.\n");
    for r in 0..rows {
        let y = -18.0 + 36.0 * f64::from(r) / f64::from(rows);
        for k in 0..=points {
            let k = if r % 2 == 0 { k } else { points - k };
            let x = -18.0 + 36.0 * f64::from(k) / f64::from(points);
            let z = -2.0 + (x / 4.0).sin() * (y / 5.0).cos();
            writeln!(p, "G1 X{x:.3} Y{y:.3} Z{z:.3} F900.").unwrap();
        }
    }
    p + "G0 Z5.\nM30\n"
}

#[test]
fn a_surface_is_cut_the_same_on_each_control() {
    let text = surface(30, 60);
    let model = block([-20.0, -20.0, -10.0], [20.0, 20.0, -2.0]);
    let clamp = Fixture::new([15.0, 15.0, -10.0], [20.0, 20.0, 4.0]).unwrap();
    for control in [
        "linuxcnc",
        "tormach",
        "fanuc",
        "centroid",
        "haas",
        "grbl",
        "grblhal",
        "mach3",
        "mach4",
        "mazak",
        "okuma",
        "sinumerik",
    ] {
        let mut cfg = config(control);
        cfg.resolution = 0.4;
        let (moves, _) = same(&text, &cfg, Some(&model), &[clamp]);
        // Grbl has no M6, Okuma and SINUMERIK have words of their own: their errors are the same too.
        assert!(
            moves > 1800 || matches!(control, "okuma" | "sinumerik"),
            "{control}: {moves}"
        );
    }
}

/// What the end of a program settles, and what looks back: threads, an open end, a wrong last line.
#[test]
fn holes_threads_calls_and_errors_are_the_same() {
    let table = "units mm\n1 flat 6\n4 drill 5 angle=118\n5 flat 10\n6 tap 6 pitch=1\n";
    let holes = "G21 G90 G17 G40 G49 G80 G94 G98\nT4 M6\nS2000 M3\nG0 X9. Y9. Z5.\n\
                 G81 X9. Y9. Z-8. R2. F100.\nX-9.\nG80\nG0 Z5.\nT6 M6\nS500 M3\nG0 X9. Y9. Z5.\n\
                 G84 X9. Y9. Z-6. R2. F500.\nX-9.\nX0.\nG80\nG0 Z5.\n";
    let arcs = "T1 M6\nS3000 M3\nG0 X-5. Y0. Z5.\nG1 Z-1. F100.\nG2 X-5. Y0. Z-3. I5. J0.\n\
                G93 G1 X-7. F2.\nX-9. Y3. F3.\nG94 G1 X-5. F200.\nG0 X5.\nG0 Z5.\nM98 P9\nM98 P9\n";
    let sub = "O9\nG91 G1 X1. F80.\nG90\nM99\n";
    let mut cut = 0;
    for control in ["fanuc", "haas", "centroid", "linuxcnc", "mazak", "mach3"] {
        let mut cfg = config(control);
        cfg.tools = tools::parse_table(table).unwrap();
        cfg.resolution = 0.2;
        for end in ["M30\n", "", "G1 X[\n"] {
            let text = format!("O1\n{holes}{arcs}{end}{sub}");
            let (moves, errors) = same(&text, &cfg, None, &[]);
            assert!(moves > 50, "{control}: {moves}");
            cut += errors;
        }
        same(&facing(-1.0), &cfg, None, &[]);
    }
    assert!(cut > 0, "no program has an error to compare");
}

/// The programs of `examples/` and of the plugin's tests, whatever they give.
#[test]
fn the_stored_programs_are_the_same() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seen = 0;
    for (file, control) in [
        ("examples/before-you-rerun/cover.nc", "haas"),
        ("examples/caught-it/before.nc", "haas"),
        ("examples/job-library/programs/hole-work.nc", "fanuc"),
        ("examples/job-library/programs/slots.nc", "linuxcnc"),
        ("examples/planted-mistakes/planted.nc", "haas"),
        ("examples/two-controls/arc.nc", "centroid"),
        ("plugin/package-tests/holes.nc", "haas"),
        ("plugin/package-tests/router.nc", "grbl"),
    ] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let mut cfg = config(control);
        cfg.resolution = 0.5;
        seen += same(&text, &cfg, None, &[]).0;
    }
    assert!(seen > 100, "{seen}");
}
