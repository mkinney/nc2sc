//! The way of a thread mill to its thread and out of it (#118). In a hole it is on the wall that it
//! cuts, and a feed that comes from another wall has cut that one with no thread. The moves before
//! the full turn are looked at with the axis of the coming helix, those after it with its own.
//! Provenance: our own checks.

use std::collections::BTreeSet;
use std::f64::consts::PI;

use crate::interp::Program;
use crate::thread_hole::WayOut;
use crate::threads::{Helix, SAME_AXIS_MM};

/// Where the cut in progress stands to its thread.
#[derive(Debug)]
pub(crate) enum Way {
    /// Before the full turn.
    In(WayIn),
    /// After it, in a hole.
    Out(WayOut),
}

impl Way {
    /// True when a piece of move `i` goes to another wall than the one it was at.
    pub(crate) fn turns_back(&mut self, i: usize, piece: &Piece) -> bool {
        let centre = match self {
            Way::In(w) => w.centre,
            Way::Out(w) => w.centre,
        };
        let mut stops = piece.stops(centre).into_iter().skip(1);
        stops.any(|at| match self {
            Way::In(w) => w.turns_back(i, at),
            Way::Out(w) => w.turns_back(at),
        })
    }
}

/// A part of one move: a straight one, or a part of an arc and not of its chord.
#[derive(Debug)]
pub(crate) enum Piece {
    Line([[f64; 3]; 2]),
    /// The centre, and the angle, the radius and Z at both ends.
    Arc([f64; 2], [[f64; 3]; 2]),
}

impl Piece {
    /// Part `k` of `n` of move `i`, which goes from `p` to `q`.
    pub(crate) fn of(prog: &Program, i: usize, [p, q]: [[f64; 3]; 2], k: usize, n: usize) -> Piece {
        let ends = [k, k + 1].map(|k| k as f64 / n as f64);
        let part =
            |p: [f64; 3], q: [f64; 3]| ends.map(|s| [0, 1, 2].map(|a| p[a] + (q[a] - p[a]) * s));
        let next = prog.arcs.partition_point(|a| a.moves.end <= i);
        let Some(arc) = prog.arcs.get(next).filter(|a| a.moves.contains(&i)) else {
            return Piece::Line(part(p, q));
        };
        // The chords of an arc turn through equal angles.
        let end = |at: [f64; 3], chord: usize| {
            let angle = arc.start + arc.sweep * chord as f64 / arc.moves.len() as f64;
            [angle, off(arc.centre, at), at[2]]
        };
        let chord = i - arc.moves.start;
        Piece::Arc(arc.centre, part(end(p, chord), end(q, chord + 1)))
    }

    /// Its start, where it is nearest to the axis `centre` or farthest from it, and its end, in order.
    fn stops(&self, centre: [f64; 2]) -> Vec<[f64; 3]> {
        let (c, from, to) = match self {
            Piece::Line(ends) => return vec![ends[0], nearest(centre, *ends), ends[1]],
            Piece::Arc(c, [from, to]) => (c, from, to),
        };
        let at = |s: f64| {
            let [angle, r, z] = [0, 1, 2].map(|a| from[a] + (to[a] - from[a]) * s);
            [c[0] + r * angle.cos(), c[1] + r * angle.sin(), z]
        };
        // Both are on the line through the two centres, half a turn apart.
        let line = (centre[1] - c[1]).atan2(centre[0] - c[0]);
        let (low, high) = (from[0].min(to[0]), from[0].max(to[0]));
        let first = ((low - line) / PI).ceil() as i64;
        let last = ((high - line) / PI).floor() as i64;
        let mut between: Vec<f64> = (first..=last)
            .map(|k| (line + k as f64 * PI - from[0]) / (to[0] - from[0]))
            .filter(|s| *s > 0.0 && *s < 1.0)
            .collect();
        between.sort_by(f64::total_cmp);
        let all = std::iter::once(0.0).chain(between).chain([1.0]);
        all.map(at).collect()
    }
}

/// How far a point is from an axis in X and Y.
fn off(centre: [f64; 2], at: [f64; 3]) -> f64 {
    (at[0] - centre[0]).hypot(at[1] - centre[1])
}

/// The point of a straight piece that is nearest to the axis in X and Y.
fn nearest(centre: [f64; 2], [from, to]: [[f64; 3]; 2]) -> [f64; 3] {
    let d = [0, 1, 2].map(|a| to[a] - from[a]);
    let along = (centre[0] - from[0]) * d[0] + (centre[1] - from[1]) * d[1];
    let long = d[0] * d[0] + d[1] * d[1];
    let s = if long > 0.0 {
        (along / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [0, 1, 2].map(|a| from[a] + d[a] * s)
}

#[derive(Debug)]
pub(crate) struct WayIn {
    centre: [f64; 2],
    radius: f64,
    /// The farthest from the axis, and the nearest once it has come in from there.
    far: f64,
    near: Option<f64>,
    /// The first move of the coming helix.
    until: usize,
}

impl WayIn {
    /// The way to the helix `h`, from a piece of move `i`. When the cut before ended in this piece
    /// (`back`), the way starts where the piece is nearest to the axis.
    pub(crate) fn new(h: &Helix, i: usize, piece: &Piece, back: bool) -> WayIn {
        let stops = piece.stops(h.centre);
        let far = |k: usize| off(h.centre, stops[k]);
        let from = (0..stops.len())
            .filter(|_| back)
            .min_by(|a, b| far(*a).total_cmp(&far(*b)))
            .unwrap_or(0);
        let mut way = WayIn {
            centre: h.centre,
            radius: h.radius,
            far: far(from),
            near: None,
            until: h.moves.start,
        };
        for at in &stops[from + 1..] {
            way.turns_back(i, *at);
        }
        way
    }

    /// The tool goes in towards the axis, nearer than the helix, and then out again: it was at a wall
    /// before, and goes to another one. Around a boss it never gets nearer than the helix.
    fn turns_back(&mut self, i: usize, to: [f64; 3]) -> bool {
        if i >= self.until {
            return false;
        }
        let d = off(self.centre, to);
        match &mut self.near {
            Some(near) => {
                *near = near.min(d);
                d > *near + SAME_AXIS_MM
            }
            None => {
                self.far = self.far.max(d);
                if d < self.far.min(self.radius) - SAME_AXIS_MM {
                    self.near = Some(d);
                }
                false
            }
        }
    }
}

/// The first helix of a full turn that is not over yet. The moves come in order, so it only goes on.
#[derive(Debug, Default)]
pub(crate) struct Coming {
    next: usize,
    /// `next` was looked at, and makes a full turn.
    full: bool,
}

impl Coming {
    /// The helix of a full turn that `tool` cuts at or after move `i`, when it is the next one.
    pub(crate) fn helix<'a>(
        &mut self,
        prog: &'a Program,
        i: usize,
        tool: u32,
    ) -> Option<&'a Helix> {
        while let Some(h) = prog.helices.get(self.next) {
            if h.moves.end > i && (self.full || h.full()) {
                self.full = true;
                return Some(h).filter(|h| h.tool == Some(tool));
            }
            (self.next, self.full) = (self.next + 1, false);
        }
        None
    }
}

/// The place of an axis in cells of [`SAME_AXIS_MM`].
pub(crate) fn cell([x, y]: [f64; 2]) -> (i64, i64) {
    let at = |v: f64| (v / SAME_AXIS_MM).round() as i64;
    (at(x), at(y))
}

pub(crate) fn has_axis(axes: &BTreeSet<(u32, i64, i64)>, tool: u32, centre: [f64; 2]) -> bool {
    let (x, y) = cell(centre);
    (x - 1..=x + 1).any(|x| axes.range((tool, x, y - 1)..=(tool, x, y + 1)).count() > 0)
}
