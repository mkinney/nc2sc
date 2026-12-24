//! A contour that goes round an earlier one again: a skim. With G41 or G42 both say where the edge is, so
//! one wrong coordinate shows as a stretch beside the first edge, and a wire on the wrong side as the
//! same edge with the other side named.
//! Provenance: our own rules and code; elementary plane geometry.

use super::look::Seen;
use super::notch::Edge;
use super::stops::around;
use crate::geom::{P, add, cross, dist, dot, left, mul, seg_dist, sub, unit};

/// Two edges nearer than this (mm) are one.
const SAME: f64 = 0.02;
/// A contour that has this much of its edge on an earlier one goes round it again.
const SHARE: f64 = 0.2;
/// Most places looked at on one contour.
const PLACES: f64 = 2000.0;

/// One stretch of the path with the offset on.
pub(super) struct Contour {
    pub pass: usize,
    pub kerf: f64,
    /// The edge as it is programmed, and the part of it that has something to keep beside it.
    pub all: Vec<Edge>,
    pub kept: Vec<Edge>,
    /// The part that had something to keep beside it before the later passes.
    pub then: Vec<Edge>,
}

/// How a pass differs from the earlier one that it goes round again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Off {
    pub before: usize,
    /// How long the stretch beside the first edge is, and how far off it is (mm).
    pub way: f64,
    pub far: f64,
}

/// Where the wire is, seen from the edge.
fn wire(e: &Edge) -> P {
    mul(left(unit(e.a, e.b)), e.side)
}

fn long(of: &[Edge]) -> f64 {
    of.iter().map(|e| dist(e.a, e.b)).sum()
}

/// Places along the edges, each with its edge and the way that it stands for.
fn places(of: &[Edge], kerf: f64) -> Vec<(P, &Edge, f64)> {
    let step = (kerf / 2.0).max(long(of) / PLACES);
    let mut out = Vec::new();
    // The next place is this far on.
    let mut next = step / 2.0;
    for e in of {
        let l = dist(e.a, e.b);
        while next < l {
            let f = next / l;
            out.push(([0, 1].map(|k| e.a[k] + (e.b[k] - e.a[k]) * f), e, step));
            next += step;
        }
        next -= l;
    }
    out
}

/// The nearest place on the edges: the edge, the distance, and the place.
fn nearest(p: P, of: &[Edge]) -> Option<(&Edge, f64, P)> {
    let on = |e: &Edge| {
        let d = sub(e.b, e.a);
        let l2 = dot(d, d);
        let f = if l2 > 0.0 {
            (dot(sub(p, e.a), d) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        [0, 1].map(|k| e.a[k] + d[k] * f)
    };
    let all = of.iter().map(|e| {
        let q = on(e);
        (e, dist(p, q), q)
    });
    all.min_by(|a, b| a.1.total_cmp(&b.1))
}

/// How much of the contour `k` is on the edge of `j` with the wire on the same side (`same`), or on
/// the other.
fn on(k: &[Edge], j: &[Edge], kerf: f64, same: bool) -> f64 {
    let there = places(k, kerf).into_iter().filter(|(p, e, _)| {
        let near = nearest(*p, j).filter(|n| n.1 < SAME);
        near.is_some_and(|n| (dot(wire(n.0), wire(e)) > 0.0) == same)
    });
    there.map(|p| p.2).sum()
}

/// The stretch of `k` that lies beside the edge of `j`. Past an open end of `j` nothing is beside it:
/// there `k` cuts what `j` left, such as a tab.
fn beside(k: &Contour, j: &Contour) -> Option<Off> {
    let end = |q: P, of: &Edge| {
        let last = dist(q, of.a) < 1e-9 || dist(q, of.b) < 1e-9;
        let mut other = j.then.iter().filter(|e| !std::ptr::eq(*e, of));
        last && !other.any(|e| dist(q, e.a) < SAME || dist(q, e.b) < SAME)
    };
    let (mut way, mut far) = (0.0, 0.0_f64);
    for (p, e, step) in places(&k.kept, k.kerf) {
        let Some((of, d, q)) = nearest(p, &j.then) else {
            continue;
        };
        if d > SAME && dot(wire(of), wire(e)) > 0.5 && !end(q, of) {
            way += step;
            far = far.max(d);
        }
    }
    (way > 2.0 * k.kerf).then_some(Off {
        before: j.pass,
        way,
        far,
    })
}

/// How far from `p` the line `n` goes through each of the edges, and whether that edge has the wire on the
/// same side. An edge that is nearly along `n` is left out.
fn hits(p: P, n: P, of: &[Edge]) -> impl Iterator<Item = (f64, bool)> {
    of.iter().filter_map(move |e| {
        let v = unit(e.a, e.b);
        let turn = cross(n, v);
        if turn.abs() < 0.1 {
            return None;
        }
        let far = cross(sub(e.a, p), v) / turn;
        let there = far > SAME && seg_dist(add(p, mul(n, far)), e.a, e.b) < SAME;
        there.then_some((far, dot(n, wire(e)) > 0.0))
    })
}

/// The stretch of the edge of `j` that `k` does not reach, since its own edge lies in front of that one
/// or behind it. In front of it nothing stays beside `k`, so `beside` does not see it. Where `k` has no
/// edge there, it does only a part of the contour, such as a tab.
fn missed(k: &Contour, j: &Contour) -> Option<Off> {
    let nearest = |hits: &mut dyn Iterator<Item = f64>| hits.fold(f64::MAX, f64::min);
    let (mut way, mut far) = (0.0, 0.0_f64);
    for (p, e, step) in places(&j.then, k.kerf) {
        let n = wire(e);
        let mut same = k.all.iter().filter(|o| dot(wire(o), n) > 0.5);
        if same.any(|o| seg_dist(p, o.a, o.b) < SAME) {
            continue;
        }
        let to = [(n, true), (mul(n, -1.0), false)].map(|(to, same)| {
            // Past the next edge of `j` is another place.
            let next = nearest(&mut hits(p, to, &j.then).map(|h| h.0));
            let own = hits(p, to, &k.all).filter(|h| h.1 == same && h.0 <= next + SAME);
            nearest(&mut own.map(|h| h.0))
        });
        let off = to[0].min(to[1]);
        if off < f64::MAX {
            way += step;
            far = far.max(off);
        }
    }
    (way > 2.0 * k.kerf).then_some(Off {
        before: j.pass,
        way,
        far,
    })
}

fn touch(a: &Contour, b: &Contour) -> bool {
    let of = |c: &Contour| {
        let pts: Vec<P> = c.all.iter().flat_map(|e| [e.a, e.b]).collect();
        around(&pts, SAME)
    };
    let (a, b) = (of(a), of(b));
    (0..2).all(|k| a[0][k] <= b[1][k] && b[0][k] <= a[1][k])
}

/// Compares each contour with the earlier one that it is most like.
pub(super) fn compare(contours: &[Contour], seen: &mut [Seen]) {
    for (n, k) in contours.iter().enumerate() {
        let near: Vec<&Contour> = contours[..n].iter().filter(|j| touch(j, k)).collect();
        let other = near
            .iter()
            .find(|j| on(&k.all, &j.all, k.kerf, false) > 0.5 * long(&k.all));
        if let Some(j) = other {
            seen[k.pass].across = Some(j.pass);
            continue;
        }
        // Nothing was ever beside it: it goes through air.
        let air = k.then.is_empty() && k.kept.is_empty();
        let mut best: Option<(f64, &Contour)> = None;
        for j in near.iter().copied() {
            let way = on(&k.kept, &j.then, k.kerf, true);
            if way > SHARE * long(&k.kept) && best.is_none_or(|b| way > b.0) {
                best = Some((way, j));
            }
        }
        let off = match best {
            Some((_, j)) => beside(k, j).or_else(|| missed(k, j)),
            None if air => near.iter().find_map(|j| missed(k, j)),
            None => None,
        };
        if let Some(off) = off {
            seen[k.pass].off = Some(off);
        }
    }
}
