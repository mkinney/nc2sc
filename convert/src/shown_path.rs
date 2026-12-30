//! The toolpath as the design shows it (#151): the moves of each operation as pieces (runs of feeds, or
//! of rapids, each from where the one before ends), without the points that lie on a line, and thinned
//! evenly where SolidCraft could not open them all. Only what is drawn: the simulation and the checks
//! use every move of the program. The pieces are measured in one walk over the moves and the points that
//! are shown are made in another, so that a long program never has all its points in memory (#221).
//! Provenance: our own code.

use std::ops::Range;

use gcode_sim::interp::{Move, MoveKind};
use gcode_sim::moves::Moves;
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

/// A piece while it is made. Of its points, those on a line are left out as they come; a point where the
/// path turns back is beyond the segment, so it stays.
#[derive(Debug, Default)]
struct Piece {
    /// Its points, and those that stay so far.
    all: usize,
    kept: usize,
    from: Point,
    /// The points since `from`: the last one is not settled before the next one comes.
    since: Vec<Point>,
}

impl Piece {
    fn last(&self) -> Option<Point> {
        let first = (self.all > 0).then_some(self.from);
        self.since.last().copied().or(first)
    }

    /// Adds a point. `out` takes the number of a point that stays, and the point.
    fn push(&mut self, p: Point, out: &mut dyn FnMut(usize, Point)) {
        self.all += 1;
        match self.all {
            1 => return self.from = p,
            // Only with a second point is it a piece.
            2 => out(0, self.from),
            _ => {
                let from = self.from;
                let on_line = self.since.len() < RUN
                    && (self.since.iter()).all(|&q| off(q, from, p) <= STRAIGHT_MM);
                if !on_line {
                    self.settle(out);
                }
            }
        }
        self.since.push(p);
    }

    /// The last point stays.
    fn settle(&mut self, out: &mut dyn FnMut(usize, Point)) {
        if let Some(&p) = self.since.last() {
            self.kept += 1;
            out(self.kept, p);
            self.from = p;
            self.since.clear();
        }
    }

    /// Ends the piece, if it is one, and starts anew. Returns its points, all and those that stay.
    fn end(&mut self, out: &mut dyn FnMut(usize, Point)) -> Option<(usize, usize)> {
        self.settle(out);
        let done = (self.all > 1).then_some((self.all, self.kept + 1));
        (self.all, self.kept) = (0, 0);
        done
    }
}

/// What the walks over the moves make of a piece: takes its kind (of [`KINDS`]) and, as `Ok`, the number
/// of a point that stays and the point, or, as `Err` at its end, its points, all and those that stay.
type Take<'a> = &'a mut dyn FnMut(usize, Result<(usize, Point), (usize, usize)>);

/// The open piece of each kind, and the stock's top.
#[derive(Debug, Default)]
struct Open {
    top: f64,
    pieces: [Piece; 2],
}

impl Open {
    fn see(&mut self, m: &Move, take: Take) {
        for (kind, piece) in self.pieces.iter_mut().enumerate() {
            if m.kind != KINDS[kind] {
                end(piece, kind, take);
                continue;
            }
            let from = start(m, self.top);
            if piece.last() != Some(from) {
                end(piece, kind, take);
                piece.push(from, &mut |k, p| take(kind, Ok((k, p))));
            }
            if piece.last() != Some(m.to) {
                piece.push(m.to, &mut |k, p| take(kind, Ok((k, p))));
            }
        }
    }

    fn end(&mut self, take: Take) {
        for (kind, piece) in self.pieces.iter_mut().enumerate() {
            end(piece, kind, take);
        }
    }
}

fn end(piece: &mut Piece, kind: usize, take: Take) {
    if let Some(done) = piece.end(&mut |k, p| take(kind, Ok((k, p)))) {
        take(kind, Err(done));
    }
}

/// The sizes of the pieces of a program, from its moves one at a time.
#[derive(Debug, Default)]
pub struct Pieces {
    open: Open,
    /// The points that stay of each piece, of each of [`KINDS`].
    sizes: [Vec<u32>; 2],
    /// Which of `sizes` are of each operation.
    ops: Vec<[Range<usize>; 2]>,
    all: usize,
}

impl Pieces {
    /// `top` is the stock's.
    pub fn new(top: f64) -> Pieces {
        let mut new = Pieces::default();
        new.open.top = top;
        new
    }

    /// Takes the next move, which is of operation number `op`, from 1.
    pub fn see(&mut self, op: usize, m: &Move) {
        if op > self.ops.len() {
            self.end_operation();
            let at = |kind: usize| self.sizes[kind].len();
            self.ops.push([at(0)..at(0), at(1)..at(1)]);
        }
        let (sizes, all) = (&mut self.sizes, &mut self.all);
        self.open
            .see(m, &mut |kind, what| add(sizes, all, kind, what));
    }

    fn end_operation(&mut self) {
        let (sizes, all) = (&mut self.sizes, &mut self.all);
        self.open.end(&mut |kind, what| add(sizes, all, kind, what));
        if let Some(op) = self.ops.last_mut() {
            for (of_kind, sizes) in op.iter_mut().zip(&self.sizes) {
                of_kind.end = sizes.len();
            }
        }
    }

    /// The memory of the wires when one point in `step` of one piece in `every` is shown.
    fn bytes(&self, step: usize, every: usize) -> usize {
        let mut sum = 0;
        for op in &self.ops {
            for (of_kind, sizes) in op.iter().zip(&self.sizes) {
                let mut wires = 0;
                for &n in sizes[of_kind.clone()].iter().step_by(every) {
                    // Each wire of a long piece starts at the last point of the one before.
                    let segments = thinned(n as usize, step).0 - 1;
                    let (full, rest) =
                        (segments / (WIRE_MAX_PTS - 1), segments % (WIRE_MAX_PTS - 1));
                    wires += full + usize::from(rest > 0);
                    sum += full * budget::wire(WIRE_MAX_PTS);
                    sum += if rest > 0 { budget::wire(rest + 1) } else { 0 };
                }
                sum += budget::wires(wires);
            }
        }
        sum
    }
}

/// Counts a piece at its end. The most moves are far below what a `u32` holds.
fn add(
    sizes: &mut [Vec<u32>; 2],
    all: &mut usize,
    kind: usize,
    what: Result<(usize, Point), (usize, usize)>,
) {
    if let Err((points, stay)) = what {
        *all += points;
        sizes[kind].push(u32::try_from(stay).unwrap_or(u32::MAX));
    }
}

/// The pieces that are shown, and how many points and pieces there are.
#[derive(Debug, Default)]
pub struct ShownPath {
    /// The points shown, of each of [`KINDS`].
    pts: [Vec<Point>; 2],
    pieces: [Vec<Range<usize>>; 2],
    /// The shown pieces of each operation.
    ops: Vec<[Range<usize>; 2]>,
    /// The points of the program's moves, before any is left out.
    pub all: usize,
    /// One point in this many is shown.
    pub step: usize,
    /// One piece in this many is shown.
    pub every: usize,
    count: usize,
    memory: usize,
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
    /// The path of `moves`, whose pieces are measured, in at most `budget` bytes of SolidCraft's memory
    /// (`budget.rs`). One more walk over the moves.
    pub fn new(mut measured: Pieces, moves: &Moves, ops: &[Operation], budget: usize) -> ShownPath {
        measured.end_operation();
        let count = measured.sizes.iter().map(Vec::len).sum();
        let longest = (measured.sizes.iter().flatten())
            .max()
            .map_or(0, |n| *n as usize);
        let every = smallest(count, |every| {
            measured.bytes(longest.max(1), every) <= budget
        });
        let step = smallest(longest, |step| measured.bytes(step, every) <= budget);
        let mut path = ShownPath {
            all: measured.all,
            step,
            every,
            count,
            memory: measured.bytes(step, every),
            ..ShownPath::default()
        };
        path.fill(&measured, moves, ops);
        path
    }

    /// Makes the shown points.
    fn fill(&mut self, measured: &Pieces, moves: &Moves, ops: &[Operation]) {
        let mut open = Open {
            top: measured.open.top,
            ..Open::default()
        };
        // The number of the open piece of each kind.
        let (mut op, mut at) = (0, [0; 2]);
        self.open_operation();
        moves.each(&mut |i, m| {
            while op + 1 < ops.len() && ops[op].moves.end <= i {
                open.end(&mut |kind, what| self.take(measured, op, &mut at, kind, what));
                op += 1;
                self.open_operation();
            }
            open.see(m, &mut |kind, what| {
                self.take(measured, op, &mut at, kind, what)
            });
            true
        });
        open.end(&mut |kind, what| self.take(measured, op, &mut at, kind, what));
    }

    fn open_operation(&mut self) {
        let at = |kind: usize| self.pieces[kind].len();
        self.ops.push([at(0)..at(0), at(1)..at(1)]);
    }

    fn take(
        &mut self,
        measured: &Pieces,
        op: usize,
        at: &mut [usize; 2],
        kind: usize,
        what: Result<(usize, Point), (usize, usize)>,
    ) {
        let first = measured.ops.get(op).map_or(0, |o| o[kind].start);
        let shown = (at[kind] - first).is_multiple_of(self.every);
        let points = &mut self.pts[kind];
        match what {
            Ok((k, p)) if shown => {
                let n = measured.sizes[kind]
                    .get(at[kind])
                    .map_or(0, |n| *n as usize);
                if k.is_multiple_of(thinned(n, self.step).1) || k + 1 == n {
                    points.push(p);
                }
            }
            Ok(_) => {}
            Err(_) => {
                if shown {
                    let from = self.pieces[kind].last().map_or(0, |r| r.end);
                    self.pieces[kind].push(from..points.len());
                    if let Some(of_op) = self.ops.last_mut() {
                        of_op[kind].end = self.pieces[kind].len();
                    }
                }
                at[kind] += 1;
            }
        }
    }

    /// Hands over the shown pieces of operation `op` (from 0) and kind `kind` (of [`KINDS`]).
    pub fn pieces(&self, op: usize, kind: usize) -> impl Iterator<Item = &[Point]> + '_ {
        let of_kind = self.ops[op][kind].clone();
        (self.pieces[kind][of_kind].iter()).map(move |piece| &self.pts[kind][piece.clone()])
    }

    /// The points and the pieces that are shown.
    pub fn shown(&self) -> (usize, usize) {
        let points = self.pts.iter().map(Vec::len).sum();
        (points, self.pieces.iter().map(Vec::len).sum())
    }

    /// The number of pieces, shown or not.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The memory that SolidCraft counts for the wires that are shown.
    pub fn memory(&self) -> usize {
        self.memory
    }
}

#[cfg(test)]
#[path = "shown_path_tests.rs"]
mod tests;
