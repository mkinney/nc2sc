//! Fixtures (vise jaws, clamps) as boxes in work coordinates that no part of the tool may go into
//! (#17). A straight move is tested exactly, not at sample points: the distance from the tool axis
//! to a box is convex along the move. Provenance: our own geometry (convexity and golden-section
//! search are public textbook methods).

use crate::body::Part;
use crate::collision::{Hit, side};
use crate::sim::TOUCH_MM;
use crate::tools::Tool;

/// A box that the tool must not go into (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fixture {
    min: [f64; 3],
    max: [f64; 3],
}

impl Fixture {
    /// The box between two corners. It must have a size above 0 on each axis.
    pub fn new(min: [f64; 3], max: [f64; 3]) -> Result<Fixture, String> {
        let ok = (0..3).all(|k| min[k].is_finite() && max[k].is_finite() && max[k] > min[k]);
        if ok {
            Ok(Fixture { min, max })
        } else {
            Err("the fixture must have a size above 0 in X, Y and Z".into())
        }
    }

    pub fn top(&self) -> f64 {
        self.max[2]
    }

    /// Distance in XY from (x, y) to the box, 0 over it.
    fn distance(&self, x: f64, y: f64) -> f64 {
        let out = |v: f64, k: usize| (self.min[k] - v).max(v - self.max[k]).max(0.0);
        out(x, 0).hypot(out(y, 1))
    }

    /// The deepest that the tool goes below the top of the box, and with which part, while its tip
    /// moves from `p0` to `p1`. The tool has no upper end, so a move under a bridge is a hit too.
    pub fn hit(&self, tool: &Tool, parts: &[Part], p0: [f64; 3], p1: [f64; 3]) -> Option<Hit> {
        let low = p0[2].min(p1[2]);
        if low + TOUCH_MM >= self.top() {
            return None;
        }
        let at = |s: f64| [0, 1, 2].map(|k| p0[k] + (p1[k] - p0[k]) * s);
        let apart = |r: f64| {
            (0..2).any(|k| p0[k].max(p1[k]) < self.min[k] - r || p0[k].min(p1[k]) > self.max[k] + r)
        };
        let dist = |s: f64| {
            let p = at(s);
            self.distance(p[0], p[1])
        };
        let mut worst: Option<Hit> = None;
        let cutter = Part {
            what: "cutter",
            radius: tool.radius(),
            up: 0.0,
        };
        let mut nearest = None;
        for part in std::iter::once(&cutter).chain(parts) {
            let r = side(part.radius);
            if low + part.up + TOUCH_MM >= self.top() || apart(r) {
                continue;
            }
            let s = *nearest.get_or_insert_with(|| argmin(0.0, 1.0, dist));
            if dist(s) >= r {
                continue;
            }
            // The part is over the box from `a` to `b`.
            let (a, b) = (edge(s, 0.0, r, dist), edge(s, 1.0, r, dist));
            let height = |s: f64| {
                let lift = if part.what == "cutter" {
                    tool.profile(dist(s).min(r)).unwrap_or(0.0)
                } else {
                    part.up
                };
                at(s)[2] + lift
            };
            let s = argmin(a, b, height);
            let depth = self.top() - height(s);
            if depth > TOUCH_MM && worst.is_none_or(|w| depth > w.depth) {
                let p = at(s);
                worst = Some(Hit {
                    what: part.what,
                    depth,
                    at: [p[0], p[1], height(s)],
                });
            }
        }
        worst
    }
}

/// Where the convex `f` is lowest on [lo, hi].
fn argmin(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let phi = 0.5 * (5f64.sqrt() - 1.0);
    let (mut a, mut b) = (lo, hi);
    for _ in 0..64 {
        let (c, d) = (b - phi * (b - a), a + phi * (b - a));
        if f(c) < f(d) {
            b = d;
        } else {
            a = c;
        }
    }
    let mid = 0.5 * (a + b);
    [hi, mid]
        .into_iter()
        .fold(lo, |best, s| if f(s) < f(best) { s } else { best })
}

/// From `inside`, where `dist` is below `r`, toward `end`: the last point that is still below it.
fn edge(inside: f64, end: f64, r: f64, dist: impl Fn(f64) -> f64) -> f64 {
    if dist(end) < r {
        return end;
    }
    let (mut a, mut b) = (inside, end);
    for _ in 0..60 {
        let m = 0.5 * (a + b);
        if dist(m) < r {
            a = m;
        } else {
            b = m;
        }
    }
    a
}
