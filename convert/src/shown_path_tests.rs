//! Tests of `shown_path.rs`. Provenance: our own code and programs.

use super::*;

fn straight(points: &[Point]) -> Vec<Point> {
    let (mut piece, mut out) = (Piece::default(), Vec::new());
    let mut add = |k: usize, p: Point| {
        assert_eq!(k, out.len());
        out.push(p);
    };
    for &p in points {
        piece.push(p, &mut add);
    }
    let sizes = piece.end(&mut add);
    assert_eq!(sizes, Some((points.len(), out.len())));
    out
}

/// The path of a program, as `cut.rs` makes it.
fn path(prog: &gcode_sim::interp::Program, ops: &[Operation], budget: usize) -> ShownPath {
    let (moves, mut pieces) = (Moves::Kept(&prog.moves), Pieces::new(0.0));
    moves.each(&mut |i, m| {
        let op = ops.iter().position(|o| o.moves.contains(&i));
        pieces.see(op.unwrap() + 1, m);
        true
    });
    ShownPath::new(pieces, &moves, ops, budget)
}

#[test]
fn points_on_a_line_go_and_corners_stay() {
    let line = [
        [0.0; 3],
        [1.0, 0.0, 0.0],
        [2.0, 0.0009, 0.0],
        [3.0, 0.0, 0.0],
    ];
    assert_eq!(straight(&line), [line[0], line[3]]);
    let bent = [[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.01, 0.0], [3.0, 0.0, 0.0]];
    assert_eq!(straight(&bent), bent);
}

#[test]
fn a_turn_back_on_the_same_line_stays() {
    let back = [[0.0; 3], [10.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
    assert_eq!(straight(&back), back);
    let there_and_back = [[0.0; 3], [10.0, 0.0, 0.0], [0.0; 3]];
    assert_eq!(straight(&there_and_back), there_and_back);
}

/// Many small steps of a slow curve: no left-out point is far from what is drawn.
#[test]
fn small_errors_do_not_add_up() {
    let at = |k: usize| {
        let a = k as f64 * 1e-4;
        [50.0 * a.cos(), 50.0 * a.sin(), 0.0]
    };
    let arc: Vec<Point> = (0..3000).map(at).collect();
    let kept = straight(&arc);
    assert!(kept.len() < 200, "{}", kept.len());
    for &p in &arc {
        let near = kept.windows(2).map(|w| off(p, w[0], w[1]));
        assert!(near.fold(f64::MAX, f64::min) <= STRAIGHT_MM);
    }
}

#[test]
fn a_thinned_piece_keeps_its_ends_and_ten_points() {
    assert_eq!(thinned(10, 100), (10, 1));
    assert_eq!(thinned(101, 4), (26, 4));
    assert_eq!(thinned(102, 4), (27, 4));
    let (n, step) = thinned(1000, 1000);
    assert!(n >= LEAST_POINTS, "{n} {step}");
}

#[test]
fn the_smallest_that_fits() {
    for want in 1..40 {
        assert_eq!(smallest(1000, |n| n >= want), want);
    }
    assert_eq!(smallest(7, |_| false), 7);
    assert_eq!(smallest(0, |_| true), 1);
}
fn of(text: &str) -> (gcode_sim::interp::Program, Vec<Operation>) {
    use gcode_sim::dialect::Dialect;
    use gcode_sim::interp::{Options, interpret};
    let haas = Dialect::by_name("haas").unwrap();
    let prog = interpret(text, &haas, &Options::default());
    let ops = gcode_sim::operations::operations(text, &prog, 500).0;
    (prog, ops)
}

/// A path over its budget: the long cut is thinned evenly with its ends, the short rapids stay.
#[test]
fn a_long_cut_is_thinned_and_a_short_rapid_is_not() {
    let mut text = String::from("G21 G90\nT1 M6\nG0 X0. Y0. Z5.\nG0 X1. Y3.\nG0 X0. Y0.\n");
    for k in 1..=2000 {
        text += &format!("G1 X{k}. Y{}. F100.\n", k % 2);
    }
    let (prog, ops) = of(&(text + "M30\n"));
    let whole = path(&prog, &ops, usize::MAX);
    assert_eq!((whole.step, whole.every), (1, 1));
    let budget = whole.memory() / 3;
    let path = path(&prog, &ops, budget);
    assert!(
        path.step > 1 && path.every == 1,
        "{} {}",
        path.step,
        path.every
    );
    assert!(path.memory() <= budget && path.memory() > budget / 3);
    let cuts: Vec<_> = path.pieces(0, 0).collect();
    let all: Vec<_> = whole.pieces(0, 0).collect();
    assert_eq!(cuts.len(), 1);
    assert_eq!(
        (cuts[0].first(), cuts[0].last()),
        (all[0].first(), all[0].last())
    );
    assert_eq!(cuts[0][1], all[0][path.step]);
    assert_eq!(
        path.pieces(0, 1).collect::<Vec<_>>(),
        whole.pieces(0, 1).collect::<Vec<_>>()
    );
}

/// Too many short pieces: some are left out, evenly, and the rest are whole.
#[test]
fn of_too_many_pieces_every_nth_is_shown() {
    let mut text = String::from("G21 G90\nT1 M6\nG0 X0. Y0. Z5.\n");
    for k in 1..=300 {
        text += &format!("G0 X{k}. Z1.\nG1 Z-1. F100.\nG0 Z5.\n");
    }
    let (prog, ops) = of(&(text + "M30\n"));
    let whole = path(&prog, &ops, usize::MAX);
    let budget = whole.memory() / 4;
    let path = path(&prog, &ops, budget);
    assert!(path.every > 1 && path.memory() <= budget);
    assert_eq!(
        path.shown().1,
        300_usize.div_ceil(path.every) + whole.pieces(0, 1).count().div_ceil(path.every)
    );
    assert_eq!(path.pieces(0, 0).nth(1), whole.pieces(0, 0).nth(path.every));
}
