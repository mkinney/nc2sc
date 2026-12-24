//! The toolpath as the design shows it (#151): the moves of each operation as pieces (runs of feeds, or
//! of rapids, each from where the one before ends), without the points that lie on a line, and thinned
//! evenly where SolidCraft could not open them all. Only what is drawn: the simulation and the checks
//! use every move of the program.
//! Provenance: our own code.

use std::ops::Range;

use gcode_sim::interp::{Move, MoveKind};
use gcode_sim::operations::Operation;

use crate::budget;
use crate::toolpath::{WIRE_MAX_PTS, start};

type Point = [f64; 3];

/// A point this near (mm) to the line between its neighbours is not shown.
pub const STRAIGHT_MM: f64 = 0.001;
/// At most this many points in a row are left out of a line (a bound of the work, not of the line).
const RUN: usize = 256;
/// A thinned piece keeps at least this many points, and one with no more is shown as it is: every
/// fourth point of a short retract would draw a rapid through the part.
pub const LEAST_POINTS: usize = 10;
/// The two kinds of piece of an operation, in the order of its sketches.
pub const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];

/// The pieces of the whole program and how many of their points and of themselves are shown.
#[derive(Debug, Default)]
pub struct ShownPath {
    pts: Vec<Point>,
    pieces: Vec<Range<usize>>,
    /// The pieces of each operation, for each of [`KINDS`].
    ops: Vec<[Range<usize>; 2]>,
    /// The points of the program's moves, before any is left out.
    pub all: usize,
    /// One point in this many is shown.
    pub step: usize,
    /// One piece in this many is shown.
    pub every: usize,
}

/// How far `p` is from the segment between `a` and `b`.
fn off(p: Point, a: Point, b: Point) -> f64 {
    let d = [0, 1, 2].map(|k| b[k] - a[k]);
    let w = [0, 1, 2].map(|k| p[k] - a[k]);
    let dd: f64 = d.iter().map(|v| v * v).sum();
    let dw: f64 = d.iter().zip(w).map(|(d, w)| d * w).sum();
    let s = if dd > 0.0 {
        (dw / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let e = [0, 1, 2].map(|k| w[k] - s * d[k]);
    e.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// Adds the points of `piece` to `out` without those on a line. A point where the path turns back is
/// beyond the segment, so it stays.
fn straighten(piece: &[Point], out: &mut Vec<Point>) {
    let Some((&first, rest)) = piece.split_first() else {
        return;
    };
    out.push(first);
    let mut from = 0;
    for (k, &p) in rest.iter().enumerate() {
        // `p` is `piece[k + 1]`; it stays when the line to the next point misses one point since `from`.
        let on_line = piece.get(k + 2).is_some_and(|&next| {
            k + 1 - from < RUN
                && (piece[from + 1..=k + 1].iter())
                    .all(|&q| off(q, piece[from], next) <= STRAIGHT_MM)
        });
        if !on_line {
            out.push(p);
            from = k + 1;
        }
    }
}

/// How many points of a piece of `n` are shown at one in `step`, and the step that it takes.
fn thinned(n: usize, step: usize) -> (usize, usize) {
    let step = step.min((n.max(1) - 1) / (LEAST_POINTS - 1)).max(1);
    ((n.max(1) - 1).div_ceil(step) + 1, step)
}

/// The smallest number from 1 that `fits`, by doubling and halving; `most` when none below it does.
fn smallest(most: usize, fits: impl Fn(usize) -> bool) -> usize {
    let mut high = 1;
    while high < most && !fits(high) {
        high = (high * 2).min(most);
    }
    let mut low = high / 2;
    while low + 1 < high {
        let middle = low + (high - low) / 2;
        if fits(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

impl ShownPath {
    /// The path of `moves` in at most `budget` bytes of SolidCraft's memory (`budget.rs`); `top` is the
    /// stock's.
    pub fn new(moves: &[Move], ops: &[Operation], top: f64, budget: usize) -> ShownPath {
        let mut path = ShownPath {
            step: 1,
            every: 1,
            ..ShownPath::default()
        };
        for op in ops {
            let own = &moves[op.moves.clone()];
            let of_op = KINDS.map(|kind| path.add(own, kind, top));
            path.ops.push(of_op);
        }
        let longest = path.pieces.iter().map(Range::len).max().unwrap_or(0);
        path.every = smallest(path.pieces.len(), |every| {
            path.bytes(longest.max(1), every) <= budget
        });
        path.step = smallest(longest, |step| path.bytes(step, path.every) <= budget);
        path
    }

    /// Adds the pieces of one kind in `moves`; returns which of `pieces` they are.
    fn add(&mut self, moves: &[Move], kind: MoveKind, top: f64) -> Range<usize> {
        let first = self.pieces.len();
        let mut piece: Vec<Point> = Vec::new();
        for m in moves {
            if m.kind != kind {
                self.end(&mut piece);
                continue;
            }
            let from = start(m, top);
            if piece.last() != Some(&from) {
                self.end(&mut piece);
                piece.push(from);
            }
            if piece.last() != Some(&m.to) {
                piece.push(m.to);
            }
        }
        self.end(&mut piece);
        first..self.pieces.len()
    }

    /// Keeps the open piece, if it is one, and starts anew.
    fn end(&mut self, piece: &mut Vec<Point>) {
        if piece.len() > 1 {
            self.all += piece.len();
            let from = self.pts.len();
            straighten(piece, &mut self.pts);
            self.pieces.push(from..self.pts.len());
        }
        piece.clear();
    }

    /// The memory of the wires when one point in `step` of one piece in `every` is shown.
    fn bytes(&self, step: usize, every: usize) -> usize {
        let mut sum = 0;
        for of_kind in self.ops.iter().flatten() {
            let mut wires = 0;
            for piece in self.pieces[of_kind.clone()].iter().step_by(every) {
                // Each wire of a long piece starts at the last point of the one before.
                let segments = thinned(piece.len(), step).0 - 1;
                let (full, rest) = (segments / (WIRE_MAX_PTS - 1), segments % (WIRE_MAX_PTS - 1));
                wires += full + usize::from(rest > 0);
                sum += full * budget::wire(WIRE_MAX_PTS);
                sum += if rest > 0 { budget::wire(rest + 1) } else { 0 };
            }
            sum += budget::wires(wires);
        }
        sum
    }

    /// Hands over the shown pieces of operation `op` (from 0) and kind `kind` (of [`KINDS`]).
    pub fn pieces(&self, op: usize, kind: usize) -> impl Iterator<Item = Vec<Point>> + '_ {
        let of_kind = self.ops[op][kind].clone();
        let shown = self.pieces[of_kind].iter().step_by(self.every);
        shown.map(|piece| self.thin(&self.pts[piece.clone()]))
    }

    fn thin(&self, piece: &[Point]) -> Vec<Point> {
        let (n, step) = thinned(piece.len(), self.step);
        let last = piece.len() - 1;
        (0..n).map(|k| piece[(k * step).min(last)]).collect()
    }

    /// The points and the pieces that are shown.
    pub fn shown(&self) -> (usize, usize) {
        let mut shown = (0, 0);
        for of_kind in self.ops.iter().flatten() {
            for piece in self.pieces[of_kind.clone()].iter().step_by(self.every) {
                shown.0 += thinned(piece.len(), self.step).0;
                shown.1 += 1;
            }
        }
        shown
    }

    /// The number of pieces, shown or not.
    pub fn count(&self) -> usize {
        self.pieces.len()
    }

    /// The memory that SolidCraft counts for the wires that are shown.
    pub fn memory(&self) -> usize {
        self.bytes(self.step, self.every)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(piece: &[Point]) -> Vec<Point> {
        let mut out = Vec::new();
        straighten(piece, &mut out);
        out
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
        let whole = ShownPath::new(&prog.moves, &ops, 0.0, usize::MAX);
        assert_eq!((whole.step, whole.every), (1, 1));
        let budget = whole.memory() / 3;
        let path = ShownPath::new(&prog.moves, &ops, 0.0, budget);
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
        let whole = ShownPath::new(&prog.moves, &ops, 0.0, usize::MAX);
        let budget = whole.memory() / 4;
        let path = ShownPath::new(&prog.moves, &ops, 0.0, budget);
        assert!(path.every > 1 && path.memory() <= budget);
        assert_eq!(
            path.shown().1,
            300_usize.div_ceil(path.every) + whole.pieces(0, 1).count().div_ceil(path.every)
        );
        assert_eq!(path.pieces(0, 0).nth(1), whole.pieces(0, 0).nth(path.every));
    }
}
