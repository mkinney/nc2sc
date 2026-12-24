//! The corner where a contour begins and ends. The path can run past it, and in an inside corner the wire
//! does not fit: at its end it is beside the last edge, and its kerf goes past the first one.
//! Provenance: our own rules and code; elementary plane geometry.

use super::notch::{Edge, SMALL, Seg, edge};
use crate::geom::{P, add, cross, dist, dot, left, mul, seg_dist, sub, unit};

/// A lead at 3 degrees to the first edge meets it this many offsets after the corner.
const REACH: f64 = 20.0;

/// An inside corner where a contour begins and ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tip {
    at: P,
    /// From the corner to the middle between its two edges.
    inward: P,
    /// So near to the corner (mm) the kerf does not fit between the edges.
    reach: f64,
    /// How far the kerf goes past the first edge at the end of the contour (mm).
    pub past: f64,
}

impl Tip {
    /// The wire is in the corner, where its kerf goes past an edge whatever the lead does.
    pub fn has(&self, p: P) -> bool {
        dist(p, self.at) < self.reach && dot(sub(p, self.at), self.inward) > 0.0
    }
}

/// The line `n` is a chord of the arc that the wire makes round an outside corner: the programmed edge is
/// one point there.
pub(super) fn rounds(contour: &[Seg], n: usize) -> bool {
    let centre = |s: &Seg| {
        let half = dist(s.a, s.b) / 2.0;
        let far = (s.by * s.by - half * half).max(0.0).sqrt() * s.by.signum();
        let middle = mul(add(s.a, s.b), 0.5);
        sub(middle, mul(left(unit(s.a, s.b)), far))
    };
    let c = centre(&contour[n]);
    let same = |p: P| dist(p, c) < 1e-6;
    let before = n.checked_sub(1).map(|k| &contour[k]);
    let after = contour.get(n + 1);
    before.is_some_and(|s| same(edge(s).b) || same(centre(s)))
        || after.is_some_and(|s| same(edge(s).a) || same(centre(s)))
}

/// The place where a closed contour begins and ends. Its first edge can begin after it, where the lead
/// meets the path at an angle.
pub(super) fn joint(contour: &[Seg]) -> Option<P> {
    let (s, t) = (contour.first()?, contour.last()?);
    let (first, at) = (edge(s), edge(t).b);
    let (v, from) = (unit(first.a, first.b), sub(at, first.a));
    let behind = -dot(v, from);
    let on = cross(v, from).abs() < SMALL && behind > -SMALL && behind < REACH * t.by.abs();
    on.then_some(at)
}

/// The inside corner at the place `at` where a contour begins and ends.
pub(super) fn tip(contour: &[Seg], at: P) -> Option<Tip> {
    let (s, t) = (contour.first()?, contour.last()?);
    let (first, last, by) = (edge(s), edge(t), t.by.abs());
    let (u, v) = (unit(last.a, last.b), unit(first.a, first.b));
    let turn = (cross(u, v) * last.side).atan2(dot(u, v));
    let past = by - by * turn.cos();
    (turn > 0.0 && past > SMALL).then(|| Tip {
        at,
        inward: sub(v, u),
        // A lead in the middle between the edges is one offset from both of them after this way.
        reach: past / (turn / 2.0).cos().max(1e-3) + by,
        past,
    })
}

/// The edge of the line `n` without what goes past a corner of the contour: `past` is about how long
/// that is at its start and at its end, to within `step`.
pub(super) fn within(contour: &[Seg], n: usize, past: [f64; 2], step: f64) -> Edge {
    let e = edge(&contour[n]);
    let long = dist(e.a, e.b);
    let u = unit(e.a, e.b);
    let near = 2.0 * step + contour[n].by.abs();
    // The corner is where the edge of another line crosses this one; a lead that meets that line at an
    // angle can hide its last bit.
    let corner = |way: f64| {
        let all = contour.iter().enumerate().filter(|(k, _)| *k != n);
        let ways = all.filter_map(|(_, s)| {
            let o = edge(s);
            let v = unit(o.a, o.b);
            let turn = cross(u, v);
            if turn.abs() < 0.1 {
                return None;
            }
            let at = cross(sub(o.a, e.a), v) / turn;
            let there = seg_dist(add(e.a, mul(u, at)), o.a, o.b) < 1.5 * s.by.abs();
            (there && (at - way).abs() < near).then_some(at)
        });
        let best = ways.min_by(|a, b| (a - way).abs().total_cmp(&(b - way).abs()));
        best.unwrap_or(way).clamp(0.0, long)
    };
    // At its two ends the contour can go past a corner by less than a step.
    let from = if past[0] > 0.0 || n == 0 {
        corner(past[0])
    } else {
        0.0
    };
    let to = if past[1] > 0.0 || n + 1 == contour.len() {
        corner(long - past[1])
    } else {
        long
    };
    let at = |way: f64| add(e.a, mul(u, way));
    Edge {
        a: at(from),
        b: at(to.max(from)),
        side: e.side,
    }
}
