//! What a cut takes from a part that it let go itself. A contour whose last side runs beside its own
//! lead-in (an arc that leaves it slowly) meets the kerf of that lead before its end. The part is
//! loose from there on, but the cut still ends the edge of the part, and that is right. Beside the
//! first side of the contour it is not: there the cut takes the edge off a loose part.
//! Provenance: our own rules, from how sheet cutting works in general.

use crate::cuts::Cut;
use crate::geom::{P, dist, dot, seg_cross, unit};
use crate::ring::nearest;

/// From this angle on, a last side meets the path before it in so short a way that it does not
/// matter which part of the path that is.
const STEEP_DEG: f64 = 15.0;
/// A turn of the path of more than this ends a lead-in. The chords of an arc turn less.
const CORNER_DEG: f64 = 30.0;
/// So does a smaller turn before a piece this many times longer than the one before it: a straight
/// side behind an arc, whose chords are about equally long.
const LONGER: f64 = 3.0;
const BEND_DEG: f64 = 0.1;

pub struct Own<'a> {
    /// The steps of the cut, in order, and the way along the path to the start of each.
    steps: &'a [[P; 2]],
    along: Vec<f64>,
    /// The points of the program's path.
    pts: &'a [P],
    kerf: f64,
    /// A step, the points of the loose part that it takes, and whether that part is on both of its
    /// sides.
    pub taken: Vec<(usize, u32, bool)>,
}

/// How near a step ends to the path before it, and where on that path (the way along it).
#[derive(Clone, Copy)]
struct Near {
    d: f64,
    way: f64,
}

/// The way along a path to each of its points.
fn ways(pts: impl Iterator<Item = P>) -> Vec<f64> {
    let (mut way, mut last) = (0.0, None);
    pts.map(|p| {
        way += last.map_or(0.0, |l| dist(l, p));
        last = Some(p);
        way
    })
    .collect()
}

impl Own<'_> {
    /// `steps`: the steps of `cut`.
    pub fn new<'a>(steps: &'a [[P; 2]], cut: &'a Cut) -> Own<'a> {
        Own {
            steps,
            along: ways(steps.iter().map(|s| s[0])),
            pts: &cut.pts,
            kerf: cut.kerf,
            taken: Vec::new(),
        }
    }

    /// The cut goes on in the part: it takes `sliver` points or more there, without those on the
    /// edge of the part up to the place where the contour ends.
    pub fn cuts_on(&self, sliver: u32) -> bool {
        let all: u32 = self.taken.iter().map(|t| t.1).sum();
        if all < sliver {
            return false;
        }
        let first = self.taken.iter().map(|t| t.0).min();
        let Some(end) = first.and_then(|s| self.closes(s)) else {
            return true;
        };
        let counts = self.taken.iter().filter(|(s, _, both)| *both || *s > end);
        counts.map(|t| t.1).sum::<u32>() >= sliver
    }

    /// The step where the contour ends beside its lead-in, from 20 kerfs before the step `at` to 20
    /// kerfs after it: the path has come to within a kerf of the path before it, and comes no
    /// nearer. With a kerf offset that can be half a kerf from it.
    fn closes(&self, at: usize) -> Option<usize> {
        let most = 20.0 * self.kerf;
        let here = *self.along.get(at)?;
        let from = self.along.partition_point(|w| *w < here - most);
        let mut last = None::<(usize, Near)>;
        for k in from..self.steps.len() {
            let n = self.near(k);
            if last.is_some_and(|(_, l)| n.d >= l.d - self.kerf / 1000.0) {
                break;
            }
            // It is there and turns away: a lead-out, which can cross the path before it.
            let turns = |(e, l): (usize, Near)| {
                let turn = dot(self.direction(e), self.direction(k));
                l.d <= self.kerf / 2.0 && turn < CORNER_DEG.to_radians().cos()
            };
            if last.is_some_and(turns) {
                break;
            }
            if self.along[k] > here + most {
                return None;
            }
            last = (n.d <= self.kerf).then_some((k, n));
        }
        // It ends near its own path. One that never came near it has no such end.
        let (end, n) = last?;
        self.beside_lead(at, end, n.way).then_some(end)
    }

    /// From the step `at` to the step `end` the cut runs beside its own lead-in, which ends at
    /// `way` along the path. A lead-in ends at a point of the program, and it has no corner beside
    /// the last side: the path behind its corner is the first side of the contour.
    fn beside_lead(&self, at: usize, end: usize, way: f64) -> bool {
        // The step of the path just before that place.
        let before = self.along.partition_point(|w| *w < way - self.kerf / 4.0);
        let lead = self.direction(before.saturating_sub(1));
        if dot(self.direction(end), lead).abs() < STEEP_DEG.to_radians().cos() {
            return true;
        }
        let points = ways(self.pts.iter().copied());
        let from = self.near(at).way - self.kerf;
        let corner = |k: usize| {
            let p = &self.pts[k - 1..=k + 1];
            let turn = dot(unit(p[0], p[1]), unit(p[1], p[2]));
            let longer = dist(p[1], p[2]) > LONGER * dist(p[0], p[1]);
            turn < CORNER_DEG.to_radians().cos() || longer && turn < BEND_DEG.to_radians().cos()
        };
        points.iter().any(|w| (w - way).abs() <= 0.75 * self.kerf)
            && !(1..self.pts.len() - 1)
                .any(|k| points[k] >= from && points[k] < way - self.kerf && corner(k))
    }

    fn direction(&self, k: usize) -> P {
        self.steps.get(k).map_or([0.0; 2], |s| unit(s[0], s[1]))
    }

    /// How near the step `k` ends to the path more than three kerfs before it.
    fn near(&self, k: usize) -> Near {
        let [from, to] = self.steps[k];
        let mut best = Near {
            d: f64::MAX,
            way: 0.0,
        };
        for (t, way) in self.steps[..k].iter().zip(&self.along).rev() {
            if self.along[k] - way - dist(t[0], t[1]) <= 3.0 * self.kerf {
                continue;
            }
            if let Some(p) = seg_cross(from, to, t[0], t[1]) {
                let way = way + dist(t[0], p);
                return Near { d: 0.0, way };
            }
            let p = nearest(to, t[0], t[1]);
            if dist(to, p) < best.d {
                let way = way + dist(t[0], p);
                best = Near {
                    d: dist(to, p),
                    way,
                };
            }
        }
        best
    }
}
