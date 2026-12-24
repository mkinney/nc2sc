//! The contours with G41 or G42 as they are programmed, before the offset moves them: what a skim has to
//! repeat.
//! Provenance: our own rules and code; elementary plane geometry.

use std::f64::consts::TAU;

use crate::geom::{CHORD_MM, Elem, P, area, dist, dot, left, mul, sub};
use crate::read::Item;

/// Two places nearer than this (mm) are one: more than the rounding of 0.0001 inch in X and in Y.
pub(super) const SAME: f64 = 0.005;
/// A contour that goes on for this much of its outline after it closed goes round again.
const LAP: f64 = 0.25;
/// The contour closes at one of this many points after its start: arc leads come before it.
const LEAD: usize = 1000;

/// One contour, without the line that brings the offset on.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// The first and the last pass that it is cut in.
    pub passes: [usize; 2],
    pub elems: Vec<Elem>,
    /// G41: the wire is on the left.
    pub left: bool,
}

/// The part of a move between two shares of its way, 0 to 1.
fn part(e: &Elem, [from, to]: [f64; 2]) -> Elem {
    match *e {
        Elem::Line { a, b } => {
            let at = |f: f64| [0, 1].map(|k| a[k] + (b[k] - a[k]) * f);
            Elem::Line {
                a: at(from),
                b: at(to),
            }
        }
        Elem::Arc {
            c,
            r0,
            r1,
            a0,
            sweep,
        } => {
            let r = |f: f64| r0 + (r1 - r0) * f;
            Elem::Arc {
                c,
                r0: r(from),
                r1: r(to),
                a0: a0 + sweep * from,
                sweep: sweep * (to - from),
            }
        }
    }
}

fn way(e: &Elem) -> f64 {
    match *e {
        Elem::Line { a, b } => dist(a, b),
        Elem::Arc { r0, r1, sweep, .. } => (r0 + r1) / 2.0 * sweep.abs(),
    }
}

/// The share of the way along the move at which it goes through the point.
fn share(e: &Elem, p: P) -> Option<f64> {
    let f = match *e {
        Elem::Line { a, b } => dot(sub(p, a), sub(b, a)) / dot(sub(b, a), sub(b, a)),
        Elem::Arc {
            c,
            r0,
            r1,
            a0,
            sweep,
        } => {
            let d = sub(p, c);
            let r = dist(p, c);
            if r < r0.min(r1) - SAME || r > r0.max(r1) + SAME {
                return None;
            }
            let turn = (d[1].atan2(d[0]) - a0) * sweep.signum();
            turn.rem_euclid(TAU) / sweep.abs()
        }
    };
    let there = f > 0.0 && f < 1.0 && dist(part(e, [0.0, f]).end(), p) < SAME;
    there.then_some(f)
}

fn on(e: &Elem, p: P) -> bool {
    dist(e.start(), p) < SAME || dist(e.end(), p) < SAME || share(e, p).is_some()
}

/// The direction of the move at the point.
fn heading(e: &Elem, p: P) -> P {
    match *e {
        Elem::Line { a, b } => sub(b, a),
        Elem::Arc { c, sweep, .. } => mul(left(sub(p, c)), sweep.signum()),
    }
}

impl Drawn {
    pub(super) fn points(&self) -> Vec<P> {
        self.elems.iter().flat_map(|e| e.points(CHORD_MM)).collect()
    }

    /// Its two ends when it is not closed, each with the direction in which its edge goes on there.
    pub(super) fn ends(&self) -> Option<[(P, P); 2]> {
        let (first, last) = (self.elems.first()?, self.elems.last()?);
        let (a, b) = (first.start(), last.end());
        let on = [mul(first.tangents()[0], -1.0), last.tangents()[1]];
        (dist(a, b) > SAME).then_some([(a, on[0]), (b, on[1])])
    }

    /// The wire is inside of the contour: it cuts an opening, and no punch.
    pub(super) fn opening(&self) -> bool {
        (area(&self.points()) > 0.0) == self.left
    }

    /// The bits of its moves, cut where one of these contours has a corner or an end.
    pub(super) fn bits(&self, at: &[&Drawn]) -> Vec<Elem> {
        let ends =
            |d: &&Drawn| -> Vec<P> { d.elems.iter().flat_map(|e| [e.start(), e.end()]).collect() };
        let ends: Vec<P> = at.iter().flat_map(ends).collect();
        let mut out = Vec::new();
        for e in &self.elems {
            let mut cut: Vec<f64> = ends.iter().filter_map(|p| share(e, *p)).collect();
            cut.extend([0.0, 1.0]);
            cut.sort_by(f64::total_cmp);
            out.extend(cut.windows(2).map(|w| part(e, [w[0], w[1]])));
        }
        out.retain(|e| way(e) > SAME);
        out
    }

    /// The bit lies on one move of this contour. Gives whether it goes the same way.
    pub(super) fn along(&self, bit: &Elem) -> impl Iterator<Item = bool> {
        let pts = [0.0, 0.25, 0.5, 0.75, 1.0].map(|f| part(bit, [0.0, f]).end());
        let ahead = part(bit, [0.49, 0.51]);
        let toward = sub(ahead.end(), ahead.start());
        let all = self.elems.iter();
        let there = all.filter(move |o| pts.iter().all(|p| on(o, *p)));
        there.map(move |o| dot(heading(o, pts[2]), toward) > 0.0)
    }

    /// It closes, and then goes round again with no new G41 or G42.
    pub(super) fn laps(&self) -> bool {
        let mut pts: Vec<P> = self.elems.iter().map(Elem::start).collect();
        pts.extend(self.elems.last().map(Elem::end));
        let mut ways = vec![0.0];
        for e in &self.elems {
            ways.push(ways[ways.len() - 1] + way(e));
        }
        let all = ways[ways.len() - 1];
        (0..pts.len().min(LEAD)).any(|i| {
            (i + 1..pts.len()).any(|k| {
                let round = ways[k] - ways[i];
                if dist(pts[i], pts[k]) > SAME || ways[i] > round || all - ways[k] < LAP * round {
                    return false;
                }
                // A slit in and back is no lap.
                let of: Vec<P> = self.elems[i..k]
                    .iter()
                    .flat_map(|e| e.points(CHORD_MM))
                    .collect();
                area(&of).abs() > SAME * round
            })
        })
    }
}

/// The contours of the program, in their order.
pub(super) fn drawn(items: &[Item]) -> Vec<Drawn> {
    let mut out: Vec<Drawn> = Vec::new();
    let mut pass = 0_usize;
    // The number of the offset of the contour that is open.
    let mut open = None;
    for i in items {
        match i {
            Item::On { .. } => pass += 1,
            Item::Jump { .. } => open = None,
            Item::Move {
                elem,
                comp: Some(c),
                ..
            } if pass > 0 => match out.last_mut().filter(|_| open == Some(c.id)) {
                Some(d) => {
                    d.passes[1] = pass - 1;
                    if way(elem) > 1e-6 {
                        d.elems.push(*elem);
                    }
                }
                None => {
                    open = Some(c.id);
                    out.push(Drawn {
                        passes: [pass - 1; 2],
                        elems: Vec::new(),
                        left: c.by.is_sign_positive(),
                    });
                }
            },
            Item::Move { .. } => open = None,
            _ => {}
        }
    }
    out.retain(|d| !d.elems.is_empty());
    out
}
