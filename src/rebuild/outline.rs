//! The exact outline of a cut region: each point of a traced loop has the curve that cut it, and
//! neighbours on the same curve become one line or one arc, joined where the curves cross.
//! Provenance: our own method.

use std::f64::consts::{PI, TAU};

use serde::Serialize;

use super::path::{Curve, P, dist};

/// One piece of an outline (mm).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Piece {
    Line {
        from: P,
        to: P,
    },
    Arc {
        from: P,
        /// The middle of the arc, on it.
        mid: P,
        to: P,
        centre: P,
        radius: f64,
    },
    Circle {
        centre: P,
        radius: f64,
    },
}

/// The edge points `start..start + len` (cyclic), which lie on one curve.
#[derive(Debug, Clone, Copy)]
struct Run {
    curve: Curve,
    start: usize,
    len: usize,
}

/// Gives the longer runs each neighbour whose points are all within `tol` of their curve.
fn absorb(runs: Vec<Run>, points: &[(P, Curve)], tol: f64) -> Vec<Run> {
    let n = runs.len();
    let mut runs: Vec<Option<Run>> = runs.into_iter().map(Some).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(runs[i].map_or(0, |r| r.len)));
    for i in order {
        let Some(mut run) = runs[i] else { continue };
        for forward in [true, false] {
            loop {
                let j = if forward { next[i] } else { prev[i] };
                let Some(o) = runs[j].filter(|_| j != i) else {
                    break;
                };
                let fits = |k: usize| {
                    let (p, _) = points[(o.start + k) % points.len()];
                    run.curve.dist(p) <= tol
                };
                if !(0..o.len).all(fits) {
                    break;
                }
                run.len += o.len;
                if forward {
                    next[i] = next[j];
                    prev[next[j]] = i;
                } else {
                    run.start = o.start;
                    prev[i] = prev[j];
                    next[prev[j]] = i;
                }
                runs[j] = None;
                runs[i] = Some(run);
            }
        }
    }
    runs.into_iter().flatten().collect()
}

/// The corner between two curves: where they cross near `at`, or between them when they only
/// touch or run beside each other.
fn corner(a: &Curve, b: &Curve, at: P, cell: f64) -> P {
    let hit = a
        .cross(b)
        .into_iter()
        .min_by(|p, q| dist(*p, at).total_cmp(&dist(*q, at)));
    if let Some(p) = hit.filter(|p| dist(*p, at) <= 2.0 * cell) {
        return p;
    }
    let (p, q) = (a.project(at), b.project(at));
    [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]
}

fn wrap(a: f64) -> f64 {
    (a + PI).rem_euclid(TAU) - PI
}

fn angle(c: P, p: P) -> f64 {
    (p[1] - c[1]).atan2(p[0] - c[0])
}

/// True when the closed ring of points goes round `c`: its turn about `c` is a full one, not zero.
fn surrounds(points: &[(P, Curve)], c: P) -> bool {
    let next = points.iter().cycle().skip(1);
    let turn: f64 = points
        .iter()
        .zip(next)
        .map(|((p, _), (q, _))| wrap(angle(c, *q) - angle(c, *p)))
        .sum();
    turn.abs() > PI
}

/// The outline of one loop from its edge points in order, or `None` when no area is left.
/// Curves within `fit` of each other are taken as one.
pub fn outline(points: &[(P, Curve)], cell: f64, fit: f64) -> Option<Vec<Piece>> {
    let mut runs: Vec<Run> = Vec::new();
    for (i, (_, c)) in points.iter().enumerate() {
        match runs.last_mut() {
            Some(r) if r.curve == *c => r.len += 1,
            _ => runs.push(Run {
                curve: *c,
                start: i,
                len: 1,
            }),
        }
    }
    // First the same curve from several passes, then the curves that differ only by rounding.
    let runs = absorb(absorb(runs, points, 1e-4), points, fit);
    if let [Run { curve, .. }] = runs[..] {
        return match curve {
            Curve::Circle { c, r } if surrounds(points, c) => Some(vec![Piece::Circle {
                centre: c,
                radius: r,
            }]),
            // A sliver beside one arc or one line: the tip of a cusp.
            _ => None,
        };
    }
    let n = runs.len();
    let point = |i: usize| points[i % points.len()].0;
    let corners: Vec<P> = (0..n)
        .map(|i| {
            let (a, b) = (&runs[i], &runs[(i + 1) % n]);
            let (p, q) = (point(a.start + a.len - 1), point(b.start));
            let at = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            corner(&a.curve, &b.curve, at, cell)
        })
        .collect();
    let mut out = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        let (from, to) = (corners[(i + n - 1) % n], corners[i]);
        match run.curve {
            Curve::Line { .. } => {
                if dist(from, to) > 1e-5 {
                    out.push(Piece::Line { from, to });
                }
            }
            Curve::Circle { c, r } => {
                let start = angle(c, from);
                let (mut sweep, mut last) = (0.0, start);
                for p in (run.start..run.start + run.len).map(point).chain([to]) {
                    let w = angle(c, p);
                    sweep += wrap(w - last);
                    last = w;
                }
                if sweep.abs() * r > 1e-5 {
                    let m = start + sweep / 2.0;
                    out.push(Piece::Arc {
                        from,
                        mid: [c[0] + r * m.cos(), c[1] + r * m.sin()],
                        to,
                        centre: c,
                        radius: r,
                    });
                }
            }
        }
    }
    (out.len() > 1).then_some(out)
}

/// Most sides of the polygon of one arc: within 5e-12 of the radius on a full circle.
const MAX_SIDES: f64 = 1e6;

/// The outline as the corners of a polygon whose sides are within 0.002 mm and a tenth of a cell
/// of it.
pub fn polygon(pieces: &[Piece], cell: f64) -> Vec<P> {
    let tol = (0.1 * cell).min(0.002);
    let mut out = Vec::new();
    let mut arc = |c: P, r: f64, start: f64, sweep: f64| {
        // A side over the angle `step` is 2 r sin^2(step / 4) from its arc.
        let step = 4.0 * (tol / (2.0 * r.max(tol))).sqrt().asin();
        let n = (sweep.abs() / step).ceil().clamp(1.0, MAX_SIDES) as usize;
        for k in 0..n {
            let w = start + sweep * k as f64 / n as f64;
            out.push([c[0] + r * w.cos(), c[1] + r * w.sin()]);
        }
    };
    for p in pieces {
        match *p {
            Piece::Circle { centre, radius } => arc(centre, radius, 0.0, TAU),
            Piece::Arc {
                from,
                mid,
                to,
                centre: c,
                radius,
            } => {
                let (a, m, b) = (angle(c, from), angle(c, mid), angle(c, to));
                arc(c, radius, a, wrap(m - a) + wrap(b - m));
            }
            // One corner: the start of the line.
            Piece::Line { from, .. } => arc(from, 0.0, 0.0, 0.0),
        }
    }
    out
}
