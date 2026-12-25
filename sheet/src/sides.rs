//! The sides and the corners of a closed contour: whether one of its sides can be too low, slant or have
//! a step. Such a contour behind a flat lead-in can be a slip that cuts the edge off a loose part, so it
//! is not excused (#156, #183; contour.rs).
//! Provenance: our own rules, from how sheet cutting works in general; elementary plane geometry.

use crate::geom::{P, add, cross, dist, dot, mul, sub, unit};

/// Most steps of work for one cut; past them nothing is excused.
pub const MOST: usize = 50_000_000;
/// A step beside the place where a contour closes: how far from it (kerfs) no corner may be, and how
/// far at least the contour may turn one way only. A last side that is up to 1.4 kerfs too low, and
/// rises to the start at 10 degrees or more, does so within the first of the two.
const NO_CORNER: f64 = 8.0;
const ONE_WAY: f64 = 20.0;
/// A side that goes on this near to its old line (kerfs) after a corner has a step that can be a slip.
/// It is the distance that counts as a missed end in `not-closed` too (`gap.rs`).
const STEP: f64 = 5.0;
/// A move at less than this (degrees) to that line, and that near to it, is a side that slants. A small
/// chamfer is one too: nothing tells the two apart.
const SLANT_DEG: f64 = 80.0;
/// Turns the other way that are less than this in all (degrees) are from rounded numbers.
const ROUNDED_DEG: f64 = 0.1;
/// How far a point of a program can be off from rounding (mm): half of 0.0001 inch, and a little.
const ROUNDED_MM: f64 = 0.0015;
/// A turn of more than this is a corner. Two moves that turn less into each other are one side that
/// slants; the chords of an arc turn less too.
pub const CORNER_DEG: f64 = 20.0;
/// An arc round a corner that turns more than this (degrees) has no corner near it to put back.
const SHARPEST_DEG: f64 = 150.0;

/// The turn at `p` from `a` to `b` (degrees).
fn turn_at([a, p, b]: [P; 3]) -> f64 {
    let (come, go) = (unit(a, p), unit(p, b));
    cross(come, go).atan2(dot(come, go)).to_degrees()
}

/// A closed line of the points of a contour; the first one is the place where it closes.
#[derive(Debug)]
pub struct Sides {
    pts: Vec<P>,
    /// For each of them: a move of the program ends there. The others are on an arc.
    ends: Vec<bool>,
}

impl Sides {
    /// The contour from the point `from` of the path to the point `to`, after which it is back at the
    /// first one. `ends`: a move of the program ends at a point. `by`: for each side of the path, the
    /// kerf offset in force. The arc that G41 and G42 put round an outside corner is taken back to the
    /// corner: it is no part of the program.
    pub fn new(
        path: &[P],
        [from, to]: [usize; 2],
        ends: impl Fn(usize) -> bool,
        by: &[f64],
        [kerf, same]: [f64; 2],
    ) -> Sides {
        let turn = |k: usize| Some(turn_at([path[k - 1], path[k], *path.get(k + 1)?]));
        let long = |k: usize| Some(dist(path[k], *path.get(k + 1)?));
        // Such an arc that starts at the point `i`: the number of its last point, and the corner. Its
        // chords tell the angle, for its radius is the offset.
        let round = |i: usize| -> Option<(usize, P)> {
            let (r, chord) = (by.get(i)?.abs(), long(i)?);
            if !ends(i) || chord >= 2.0 * r {
                return None;
            }
            let half = (chord / (2.0 * r)).asin().to_degrees();
            let like = |a: f64, b: f64| (a.abs() - b).abs() <= 0.01 * b;
            let mut j = i + 1;
            while !ends(j) && like(turn(j)?, 2.0 * half) && like(long(j)?, chord) {
                j += 1;
            }
            let all = 2.0 * half * (j - i) as f64;
            // Where the move after it is an arc, only the points in the middle tell the radius.
            if ends(j) || j == i + 1 && !like(turn(j)?, half) || all > SHARPEST_DEG {
                return None;
            }
            // From the first chord back to the direction in which the arc starts.
            let (s, c) = (half * turn(i + 1)?.signum()).to_radians().sin_cos();
            let [x, y] = unit(path[i], path[i + 1]);
            let on = [x * c + y * s, y * c - x * s];
            let way = r * (all / 2.0).to_radians().tan();
            Some((j, add(path[i], mul(on, way))))
        };
        let mut out = Sides {
            pts: Vec::new(),
            ends: Vec::new(),
        };
        let mut i = from;
        while i <= to {
            let (last, p) = round(i).unwrap_or((i, path[i]));
            out.pts.push(p);
            out.ends.push(ends(i));
            i = last + 1;
        }
        // A contour can close in the first chords of an arc that leads out. They are no side of it: with
        // them the last side would end in an arc, and its bend at the start would not be seen.
        if let Some(e) = out.ends.iter().rposition(|e| *e)
            && e > 0
            && dist(out.pts[e], path[from]) < kerf
        {
            out.pts.truncate(e + 1);
            out.ends.truncate(e + 1);
        }
        // The first point is not said twice.
        if out.pts.last().is_some_and(|p| dist(*p, path[from]) <= same) && out.pts.len() > 1 {
            out.pts.pop();
            out.ends.pop();
        }
        out
    }

    /// How far the contour turns at its point `i` (degrees).
    fn turn(&self, i: usize) -> f64 {
        let n = self.pts.len();
        turn_at([i + n - 1, i, i + 1].map(|k| self.pts[k % n]))
    }

    /// Two moves do not go on into each other at the point `i`, by more than rounded numbers do. Moves
    /// that are shorter than the kerf are looked past, so that they do not share a bend among them. The
    /// first chord of an arc is half of the turn between two chords off the direction of the arc.
    fn is_kink(&self, i: usize, kerf: f64) -> bool {
        let n = self.pts.len();
        if !self.ends[i] {
            return false;
        }
        let (mut arcs, mut tilt) = (0.0, 0.0);
        let far = [n - 1, 1].map(|step| {
            let mut k = (i + step) % n;
            let next = |k: usize| (k + step) % n;
            while dist(self.pts[i], self.pts[k]) < kerf
                && self.ends[k]
                && self.ends[next(k)]
                && next(k) != i
            {
                k = next(k);
            }
            let long = dist(self.pts[i], self.pts[k]);
            if self.ends[k] {
                tilt += 2.0 * ROUNDED_MM / long.max(kerf);
            } else {
                // By the radius of the arc.
                tilt += 2.0 * ROUNDED_MM * self.turn(k).to_radians().abs() / long;
                arcs += self.turn(k) / 2.0;
            }
            self.pts[k]
        });
        let bend = turn_at([far[0], self.pts[i], far[1]]) - arcs;
        bend.abs() > tilt.to_degrees()
    }

    /// Beside the place where it closes it has no step: no corner is near that place, and along the
    /// whole of the two sides that meet there the contour turns only one way, with no small bend from
    /// one move to the next. The place itself can be a clear corner. A last side that is too low goes
    /// up to the start, by its lead-out or in a slant, and there it turns back; a slant over the whole
    /// side, or from a place far back on it, only shows as a small bend (#183).
    pub fn has_no_step(&self, kerf: f64) -> bool {
        let n = self.pts.len();
        let small = |i: usize| self.turn(i).abs() <= CORNER_DEG;
        if small(0) && self.is_kink(0, kerf) {
            return false;
        }
        let mut turns = vec![self.turn(0)];
        // From the start on, and from the end back.
        for back in [false, true] {
            let (mut way, mut side) = (0.0, true);
            for k in 1..n {
                let [i, last] = [k, k - 1].map(|k| if back { (n - k) % n } else { k });
                way += dist(self.pts[last], self.pts[i]);
                side &= small(i);
                if way > ONE_WAY * kerf && !side {
                    break;
                }
                if way <= NO_CORNER * kerf && !side || side && self.is_kink(i, kerf) {
                    return false;
                }
                turns.push(self.turn(i));
            }
        }
        let sum = |sign: f64| turns.iter().map(|t| (sign * t).max(0.0)).sum::<f64>();
        sum(1.0).min(sum(-1.0)) <= ROUNDED_DEG
    }

    /// Somewhere, seen from one of its two ends, the path takes a corner and then goes on in its old
    /// direction, or nearly so, no more than [`STEP`] kerfs beside its old line. That can be a side that
    /// is too low up to there, or that comes up to its line in a slant.
    pub fn has_step(&self, kerf: f64, work: &mut usize) -> bool {
        let n = self.pts.len();
        let mut from = |i: usize, back: bool| {
            let at = |k: usize| self.pts[(if back { i + n - k % n } else { i + k }) % n];
            let (corner, on) = (at(0), unit(at(n - 1), at(0)));
            for k in 1..n {
                *work = work.saturating_add(1);
                let along = dot(unit(at(k - 1), at(k)), on);
                let near = cross(on, sub(at(k), corner)).abs() <= STEP * kerf;
                let slants = near && along > SLANT_DEG.to_radians().cos();
                let again = k > 1 && along >= CORNER_DEG.to_radians().cos();
                if slants || again || *work > MOST {
                    return true;
                }
                if !near {
                    return false;
                }
            }
            false
        };
        let corner = |i: &usize| self.turn(*i).abs() > CORNER_DEG;
        (0..n)
            .filter(corner)
            .any(|i| from(i, false) || from(i, true))
    }
}
