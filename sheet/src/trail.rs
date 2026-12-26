//! The path of a cut with the way along it and the area that it turns round, up to each point, and
//! the places where it comes back near itself.
//! Provenance: a sweep along X or Y over the boxes of the segments, elementary; our own code.

use crate::geom::{P, add, cross, dist, dot, left, mul, seg_cross, sub, unit};

/// The point of the segment `a`-`b` nearest to `p`.
pub(crate) fn nearest(p: P, a: P, b: P) -> P {
    let d = sub(b, a);
    let l2 = dot(d, d);
    let t = if l2 > 0.0 {
        (dot(sub(p, a), d) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [a[0] + d[0] * t, a[1] + d[1] * t]
}

/// Where the segments `a` and `b` are nearest to each other: a point on each.
pub(crate) fn approach(a: [P; 2], b: [P; 2]) -> [P; 2] {
    if let Some(p) = seg_cross(a[0], a[1], b[0], b[1]) {
        return [p, p];
    }
    let mut best = [a[0], nearest(a[0], b[0], b[1])];
    for pair in [
        [a[1], nearest(a[1], b[0], b[1])],
        [nearest(b[0], a[0], a[1]), b[0]],
        [nearest(b[1], a[0], a[1]), b[1]],
    ] {
        if dist(pair[0], pair[1]) < dist(best[0], best[1]) {
            best = pair;
        }
    }
    best
}

/// Two places of the path that are near each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Return {
    /// The earlier and the later place.
    pub at: [P; 2],
    pub gap: f64,
    /// The way along the path from its start to the earlier place, and from there to the later one.
    pub from: f64,
    pub way: f64,
    /// The area inside of the path between the two places, closed by the line between them.
    pub area: f64,
    /// That area is on the left of the path.
    pub on_left: bool,
}

impl Return {
    /// The middle between the two places.
    pub fn middle(&self) -> P {
        mul(add(self.at[0], self.at[1]), 0.5)
    }
}

pub struct Trail<'a> {
    pts: &'a [P],
    /// Up to each point: the way along the path, and twice the area seen from the first point.
    along: Vec<f64>,
    twice: Vec<f64>,
}

impl Trail<'_> {
    pub fn new(pts: &[P]) -> Trail<'_> {
        let (mut along, mut twice) = (vec![0.0], vec![0.0]);
        for (k, w) in pts.windows(2).enumerate() {
            along.push(along[k] + dist(w[0], w[1]));
            twice.push(twice[k] + cross(sub(w[0], pts[0]), sub(w[1], pts[0])));
        }
        Trail { pts, along, twice }
    }

    /// The nearest places of the segments `i` and `j`, `i` before `j`.
    fn between(&self, i: usize, j: usize) -> Return {
        let pts = self.pts;
        self.pair(i, j, approach([pts[i], pts[i + 1]], [pts[j], pts[j + 1]]))
    }

    /// The place `p` on the segment `i` and the place `q` on the segment `j`, `i` before `j`.
    fn pair(&self, i: usize, j: usize, [p, q]: [P; 2]) -> Return {
        let pts = self.pts;
        let turn = |a: P, b: P| cross(sub(a, pts[0]), sub(b, pts[0]));
        let from = self.along[i] + dist(pts[i], p);
        let ends = turn(p, pts[i + 1]) + turn(pts[j], q) + turn(q, p);
        let twice = ends + self.twice[j] - self.twice[i + 1];
        Return {
            at: [p, q],
            gap: dist(p, q),
            from,
            way: self.along[j] + dist(pts[j], q) - from,
            area: twice.abs() / 2.0,
            on_left: twice > 0.0,
        }
    }

    /// The way along the whole path.
    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The places where the path is near its first point, and those where it is near its last one:
    /// the nearest place of each segment more than `apart` along the path away.
    pub fn end_returns(&self, apart: f64) -> impl Iterator<Item = Return> + '_ {
        let pts = self.pts;
        let sides = 0..pts.len().saturating_sub(1);
        let last = sides.len().saturating_sub(1);
        sides.flat_map(move |k| {
            let on = |p: P| nearest(p, pts[k], pts[k + 1]);
            let (start, end) = (pts[0], pts[last + 1]);
            let first = self.along[k] > apart;
            let first = first.then(|| self.pair(0, k, [start, on(start)]));
            let back = self.length() - self.along[k + 1] > apart;
            let back = back.then(|| self.pair(k, last, [on(end), end]));
            first.into_iter().chain(back)
        })
    }

    /// Goes through the places where the path is within `reach` of an earlier place more than
    /// `apart` back along it, with the numbers of both segments, until `found` says true. `skip`
    /// passes over two segments before their nearest places are looked for: it gets a distance that
    /// they are at least apart, one that they are at most apart, and the longest way between them.
    pub fn any_return(
        &self,
        reach: f64,
        apart: f64,
        skip: impl Fn([f64; 2], f64) -> bool,
        mut found: impl FnMut(usize, usize, Return) -> bool,
    ) -> bool {
        let span = |k: usize, axis: usize| {
            let (a, b) = (self.pts[k][axis], self.pts[k + 1][axis]);
            (a.min(b), a.max(b))
        };
        // Along the longer side of the path, so that few segments are near each other on the way: a
        // long straight cut in Y would else have all of its segments near at each step.
        let wide = |axis: usize| {
            let on = |f: fn(f64, f64) -> f64, from| self.pts.iter().map(|p| p[axis]).fold(from, f);
            on(f64::max, f64::MIN) - on(f64::min, f64::MAX)
        };
        let (go, other) = if wide(1) > wide(0) { (1, 0) } else { (0, 1) };
        let mut order: Vec<usize> = (0..self.pts.len().saturating_sub(1)).collect();
        order.sort_by(|a, b| span(*a, go).0.total_cmp(&span(*b, go).0));
        let mut near: Vec<usize> = Vec::new();
        for s in order {
            let (x, y) = (span(s, go).0, span(s, other));
            near.retain(|k| span(*k, go).1 + reach >= x);
            for &k in &near {
                let (v, i, j) = (span(k, other), k.min(s), k.max(s));
                let far = v.0 > y.1 + reach || y.0 > v.1 + reach;
                let way = self.along[j + 1] - self.along[i];
                if far || way <= apart || skip(self.about(i, j), way) {
                    continue;
                }
                let r = self.between(i, j);
                if r.gap <= reach && r.way > apart && found(i, j, r) {
                    return true;
                }
            }
            near.push(s);
        }
        false
    }

    /// How far the segments `i` and `j` are apart, at least and at most, from their middles.
    fn about(&self, i: usize, j: usize) -> [f64; 2] {
        let middle = |k: usize| mul(add(self.pts[k], self.pts[k + 1]), 0.5);
        let long = |k: usize| self.along[k + 1] - self.along[k];
        let apart = dist(middle(i), middle(j));
        [apart - 0.5 * (long(i) + long(j)) - 1e-9, apart]
    }

    /// The place `way` along the path, when the path is that long.
    pub fn place(&self, way: f64) -> Option<P> {
        if way < 0.0 || way > *self.along.last()? {
            return None;
        }
        let j = self.along.partition_point(|a| *a < way).max(1);
        let (a, b) = (*self.pts.get(j - 1)?, *self.pts.get(j)?);
        let l = self.along[j] - self.along[j - 1];
        let t = if l > 0.0 {
            (way - self.along[j - 1]) / l
        } else {
            0.0
        };
        Some([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
    }

    /// The path between the two places of `r`; the line between them closes it.
    pub fn round(&self, r: &Return) -> Vec<P> {
        let ways = self.along.iter().zip(self.pts);
        let mid = ways.filter(|(w, _)| **w > r.from && **w < r.from + r.way);
        let [p, q] = r.at;
        let mid = mid.map(|(_, p)| *p);
        [p].into_iter().chain(mid).chain([q]).collect()
    }

    /// The same path with the loop between the two places of `r` gone round the other way. Where the two
    /// are one place, it is the same kerf.
    pub fn turned(&self, r: &Return) -> Vec<P> {
        let part = |in_it: &dyn Fn(f64) -> bool| -> Vec<P> {
            let ways = self.along.iter().zip(self.pts);
            ways.filter(|(w, _)| in_it(**w)).map(|(_, p)| *p).collect()
        };
        let [p, q] = r.at;
        let mut out = part(&|w| w < r.from);
        out.push(p);
        let ring = self.round(r);
        out.extend(ring.iter().rev());
        out.push(q);
        out.extend(part(&|w| w > r.from + r.way));
        out.dedup_by(|a, b| dist(*a, *b) < 1e-9);
        out
    }

    /// The path crosses the line from `a` to `b`.
    pub fn crosses(&self, a: P, b: P) -> bool {
        let mut sides = self.pts.windows(2);
        sides.any(|w| seg_cross(a, b, w[0], w[1]).is_some())
    }

    /// The way along the path of each of its points between `lo` and `hi`.
    pub fn points(&self, lo: f64, hi: f64) -> &[f64] {
        let from = self.along.partition_point(|a| *a < lo);
        let to = self.along.partition_point(|a| *a <= hi);
        &self.along[from..to.max(from)]
    }

    /// The point `off` to the left of the place `way` along the path (below zero: to the right).
    pub fn beside(&self, way: f64, off: f64) -> Option<P> {
        let at = self.place(way)?;
        let j = self.along.partition_point(|a| *a < way).max(1);
        let side = left(unit(*self.pts.get(j - 1)?, *self.pts.get(j)?));
        Some(add(at, mul(side, off)))
    }
}
