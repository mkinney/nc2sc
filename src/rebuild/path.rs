//! The area that a flat tool covers along a straight move or an arc, at one depth, and the exact
//! curve that bounds it: a line or a circle beside the path, or the tool's own circle at an end.
//! Provenance: our own geometry (the offset of a segment and of an arc, textbook).

use std::f64::consts::TAU;

use super::buckets::{Buckets, Span, bucket_size, entries, place};
use crate::dexel::Stock;

pub type P = [f64; 2];

pub fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// A curve that bounds a cut area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// Through `p` along the unit vector `d`.
    Line { p: P, d: P },
    /// Centre and radius.
    Circle { c: P, r: f64 },
}

impl Curve {
    /// The point of the curve nearest to `q`.
    pub fn project(&self, q: P) -> P {
        match *self {
            Curve::Line { p, d } => {
                let t = (q[0] - p[0]) * d[0] + (q[1] - p[1]) * d[1];
                [p[0] + t * d[0], p[1] + t * d[1]]
            }
            Curve::Circle { c, r } => {
                let l = dist(q, c);
                if l < 1e-12 {
                    return [c[0] + r, c[1]];
                }
                [c[0] + (q[0] - c[0]) * r / l, c[1] + (q[1] - c[1]) * r / l]
            }
        }
    }

    pub fn dist(&self, q: P) -> f64 {
        dist(self.project(q), q)
    }

    /// Where two curves cross (none, one or two points).
    pub fn cross(&self, o: &Curve) -> Vec<P> {
        match (*self, *o) {
            (Curve::Line { p, d }, Curve::Line { p: q, d: e }) => {
                let det = d[0] * e[1] - d[1] * e[0];
                if det.abs() < 1e-9 {
                    return Vec::new();
                }
                let t = ((q[0] - p[0]) * e[1] - (q[1] - p[1]) * e[0]) / det;
                vec![[p[0] + t * d[0], p[1] + t * d[1]]]
            }
            (Curve::Line { d, .. }, Curve::Circle { c, r }) => {
                let m = self.project(c);
                let h2 = r * r - dist(m, c).powi(2);
                if h2 < 0.0 {
                    return Vec::new();
                }
                let h = h2.sqrt();
                [h, -h].map(|h| [m[0] + h * d[0], m[1] + h * d[1]]).to_vec()
            }
            (Curve::Circle { .. }, Curve::Line { .. }) => o.cross(self),
            (Curve::Circle { c, r }, Curve::Circle { c: k, r: s }) => {
                let l = dist(c, k);
                if l < 1e-9 {
                    return Vec::new();
                }
                let a = (l * l + r * r - s * s) / (2.0 * l);
                let h2 = r * r - a * a;
                if h2 < 0.0 {
                    return Vec::new();
                }
                let u = [(k[0] - c[0]) / l, (k[1] - c[1]) / l];
                let h = h2.sqrt();
                [h, -h]
                    .map(|h| [c[0] + a * u[0] - h * u[1], c[1] + a * u[1] + h * u[0]])
                    .to_vec()
            }
        }
    }
}

/// The path of the tool centre in X and Y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Path {
    Seg {
        a: P,
        b: P,
    },
    Arc {
        c: P,
        r: f64,
        start: f64,
        sweep: f64,
    },
}

impl Path {
    fn at(&self, t: f64) -> P {
        match *self {
            Path::Seg { a, b } => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            Path::Arc { c, r, start, sweep } => {
                let w = start + sweep * t;
                [c[0] + r * w.cos(), c[1] + r * w.sin()]
            }
        }
    }

    /// The part between the parameters `t0` and `t1` (0 to 1).
    fn part(&self, t0: f64, t1: f64) -> Path {
        match *self {
            Path::Seg { .. } => Path::Seg {
                a: self.at(t0),
                b: self.at(t1),
            },
            Path::Arc { c, r, start, sweep } => Path::Arc {
                c,
                r,
                start: start + sweep * t0,
                sweep: sweep * (t1 - t0),
            },
        }
    }
}

/// One cut of a flat tool: its path, its radius, and the depth at both ends (linear between).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutter {
    pub path: Path,
    pub radius: f64,
    pub z: [f64; 2],
}

/// The area covered by a [`Cutter`] at or below one depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foot {
    path: Path,
    radius: f64,
}

impl Cutter {
    /// The area that the tool covers with its tip at or below `z`.
    pub fn foot(&self, z: f64) -> Option<Foot> {
        let [z0, z1] = self.z;
        let cross = || ((z - z0) / (z1 - z0)).clamp(0.0, 1.0);
        let path = match (z0 <= z, z1 <= z) {
            (true, true) => self.path,
            (false, false) => return None,
            (true, false) => self.path.part(0.0, cross()),
            (false, true) => self.path.part(cross(), 1.0),
        };
        Some(Foot {
            path,
            radius: self.radius,
        })
    }
}

impl Foot {
    /// The nearest point of the path, and if it is an end of the path.
    fn nearest(&self, q: P) -> (P, bool) {
        match self.path {
            Path::Seg { a, b } => {
                let u = [b[0] - a[0], b[1] - a[1]];
                let uu = u[0] * u[0] + u[1] * u[1];
                if uu < 1e-18 {
                    return (a, true);
                }
                let t = ((q[0] - a[0]) * u[0] + (q[1] - a[1]) * u[1]) / uu;
                (self.path.at(t.clamp(0.0, 1.0)), !(0.0..=1.0).contains(&t))
            }
            Path::Arc { c, r, start, sweep } => {
                let w = (q[1] - c[1]).atan2(q[0] - c[0]);
                let turn = ((w - start) * sweep.signum()).rem_euclid(TAU);
                if turn <= sweep.abs() {
                    return (Curve::Circle { c, r }.project(q), false);
                }
                let (a, b) = (self.path.at(0.0), self.path.at(1.0));
                (if dist(a, q) <= dist(b, q) { a } else { b }, true)
            }
        }
    }

    /// The distance of `q` to the edge of the area: negative inside.
    pub fn depth(&self, q: P) -> f64 {
        dist(self.nearest(q).0, q) - self.radius
    }

    /// The curve that bounds the area near `q`, a point on its edge.
    pub fn curve(&self, q: P) -> Curve {
        let (n, end) = self.nearest(q);
        let tool = Curve::Circle {
            c: n,
            r: self.radius,
        };
        if end {
            return tool;
        }
        match self.path {
            Path::Seg { a, b } => {
                let l = dist(a, b);
                let d = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
                let left = (q[1] - a[1]) * d[0] - (q[0] - a[0]) * d[1];
                let s = self.radius.copysign(left);
                Curve::Line {
                    p: [a[0] - d[1] * s, a[1] + d[0] * s],
                    d,
                }
            }
            Path::Arc { c, r, .. } if dist(q, c) > r => Curve::Circle {
                c,
                r: r + self.radius,
            },
            Path::Arc { c, r, .. } if r > self.radius => Curve::Circle {
                c,
                r: r - self.radius,
            },
            Path::Arc { .. } => tool,
        }
    }

    fn bounds(&self) -> [P; 2] {
        // A 32nd of a circle rises at most 0.5 % of its radius over its chord.
        let (n, rise) = match self.path {
            // A full turn or more (a P word): the points could all be at a few places (#95).
            Path::Arc { c, r, sweep, .. } if sweep.abs() >= TAU => {
                let m = r + self.radius;
                return [c.map(|v| v - m), c.map(|v| v + m)];
            }
            Path::Arc { r, .. } => (32, 0.005 * r),
            Path::Seg { .. } => (1, 0.0),
        };
        let mut b = [[f64::MAX; 2], [f64::MIN; 2]];
        for i in 0..=n {
            let p = self.path.at(f64::from(i) / f64::from(n));
            for k in 0..2 {
                b[0][k] = b[0][k].min(p[k]);
                b[1][k] = b[1][k].max(p[k]);
            }
        }
        let m = self.radius + rise;
        [b[0].map(|v| v - m), b[1].map(|v| v + m)]
    }
}

/// All that the tools cover at one depth, with a bucket grid over the stock.
pub struct Area {
    feet: Vec<Foot>,
    origin: P,
    /// The size of a bucket (mm).
    bucket: f64,
    /// How many buckets in X and in Y.
    n: [usize; 2],
    buckets: Buckets,
}

impl Area {
    /// `margin` is how far outside an area [`Area::near`] still finds it. `take` is asked for the
    /// work, one step for each bucket and each entry in it, before the index is made.
    pub fn new(
        cutters: &[Cutter],
        z: f64,
        stock: &Stock,
        margin: f64,
        take: impl FnOnce(u64) -> Result<(), String>,
    ) -> Result<Area, String> {
        let size = [0, 1].map(|k| stock.max[k] - stock.min[k]);
        let bucket = bucket_size(size);
        let n = size.map(|s| (s / bucket).ceil() as usize + 1);
        let origin = [stock.min[0], stock.min[1]];
        let at = |q: P| [0, 1].map(|k| place(q[k] - origin[k], bucket, n[k]));
        let mut feet = Vec::new();
        let mut spans: Vec<Span> = Vec::new();
        for f in cutters.iter().filter_map(|c| c.foot(z)) {
            let [lo, hi] = f.bounds();
            let outside = |k: usize| hi[k] + margin < stock.min[k] || lo[k] - margin > stock.max[k];
            if outside(0) || outside(1) {
                continue;
            }
            let [i0, j0] = at(lo.map(|v| v - margin));
            let [i1, j1] = at(hi.map(|v| v + margin));
            spans.push([i0, i1, j0, j1]);
            feet.push(f);
        }
        take(entries(&spans)? + (n[0] * n[1]) as u64)?;
        Ok(Area {
            feet,
            origin,
            bucket,
            n,
            buckets: Buckets::new(&spans, n[0], n[1]),
        })
    }

    /// The numbers of the areas in the bucket of `q`.
    fn bucket(&self, q: P) -> &[u32] {
        let [i, j] = [0, 1].map(|k| place(q[k] - self.origin[k], self.bucket, self.n[k]));
        self.buckets.at(j * self.n[0] + i)
    }

    /// The covered areas that reach within the margin of `q`.
    fn near(&self, q: P) -> impl Iterator<Item = &Foot> {
        self.bucket(q)
            .iter()
            .filter_map(|&n| self.feet.get(n as usize))
    }

    /// How many areas [`Area::covers`] may look at for `q`.
    pub fn load(&self, q: P) -> usize {
        self.bucket(q).len()
    }

    /// `q` is covered, or within `by` of what is covered.
    pub fn covers(&self, q: P, by: f64) -> bool {
        self.near(q).any(|f| f.depth(q) <= by)
    }

    /// The edge of the area on the way from `inside` to `outside`: the point and its curve.
    pub fn edge(&self, inside: P, outside: P) -> Option<(P, Curve)> {
        let reach = dist(inside, outside);
        let near: Vec<&Foot> = self
            .near(inside)
            .filter(|f| f.depth(inside) <= reach)
            .collect();
        let at = |t: f64| [0, 1].map(|k| inside[k] + (outside[k] - inside[k]) * t);
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..40 {
            let m = (a + b) / 2.0;
            if near.iter().any(|f| f.depth(at(m)) <= 0.0) {
                a = m;
            } else {
                b = m;
            }
        }
        let q = at(a);
        let f = near
            .iter()
            .min_by(|f, g| f.depth(q).total_cmp(&g.depth(q)))?;
        Some((q, f.curve(q)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_of_a_slot_and_of_an_arc() {
        let stock = Stock {
            min: [-20.0, -20.0, -10.0],
            max: [20.0, 20.0, 0.0],
        };
        let slot = Cutter {
            path: Path::Seg {
                a: [-5.0, 0.0],
                b: [5.0, 0.0],
            },
            radius: 3.0,
            z: [0.0, -2.0],
        };
        // At Z-1 the ramp is half way: the area starts at X0.
        let a = Area::new(&[slot], -1.0, &stock, 1.0, |_| Ok(())).unwrap();
        assert!(a.covers([-2.9, 0.0], 0.0) && !a.covers([-3.1, 0.0], 0.0));
        let (q, c) = a.edge([2.0, 2.9], [2.0, 3.1]).unwrap();
        assert!((q[1] - 3.0).abs() < 1e-9 && matches!(c, Curve::Line { .. }));
        assert!(c.dist([40.0, 3.0]) < 1e-9);
        let arc = Cutter {
            path: Path::Arc {
                c: [0.0, 0.0],
                r: 10.0,
                start: 0.0,
                sweep: -std::f64::consts::PI,
            },
            radius: 3.0,
            z: [-1.0, -1.0],
        };
        let a = Area::new(&[arc], -1.0, &stock, 1.0, |_| Ok(())).unwrap();
        assert!(!a.covers([0.0, 10.0], 0.0));
        let (_, c) = a.edge([0.0, -7.1], [0.0, -6.9]).unwrap();
        assert_eq!(
            c,
            Curve::Circle {
                c: [0.0, 0.0],
                r: 7.0
            }
        );
        let (_, c) = a.edge([10.0, 2.9], [10.0, 3.1]).unwrap();
        assert!(matches!(c, Curve::Circle { r, .. } if r == 3.0));
    }
}
