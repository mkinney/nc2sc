//! Lines and arcs in the plane of the sheet, and the small vector and polygon functions on them.
//! Provenance: elementary plane geometry; RS-274/NGC arc words (NIST RS274NGC v3, public).

use std::f64::consts::TAU;

use gcode_sim::catalog::{f4, t, tr};

/// A point or a vector (mm).
pub type P = [f64; 2];

/// Arcs become chords that are at most this far from them (mm).
pub const CHORD_MM: f64 = 0.002;

/// How far chords may be from their arc in a grid of this step (mm): a hundredth of it, so
/// that the chords add little to what the outline itself may be off (#121).
pub fn chord(step: f64) -> f64 {
    (0.01 * step).min(CHORD_MM)
}

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}

pub fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The vector turned a quarter turn to the left.
pub fn left(a: P) -> P {
    [-a[1], a[0]]
}

/// The direction from `a` to `b`; zero when they are the same point.
pub fn unit(a: P, b: P) -> P {
    let l = dist(a, b);
    if l < 1e-12 {
        [0.0, 0.0]
    } else {
        mul(sub(b, a), 1.0 / l)
    }
}

/// The distance from `p` to the segment `a`-`b`.
pub fn seg_dist(p: P, a: P, b: P) -> f64 {
    let d = sub(b, a);
    let l2 = dot(d, d);
    let t = if l2 > 0.0 {
        (dot(sub(p, a), d) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, add(a, mul(d, t)))
}

/// Where the segments `a`-`b` and `c`-`d` cross, if they do.
pub fn seg_cross(a: P, b: P, c: P, d: P) -> Option<P> {
    let (u, v, w) = (sub(b, a), sub(d, c), sub(c, a));
    let den = cross(u, v);
    if den.abs() < 1e-15 {
        return None;
    }
    let (t, s) = (cross(w, v) / den, cross(w, u) / den);
    let within = |k: f64| (-1e-9..=1.0 + 1e-9).contains(&k);
    (within(t) && within(s)).then(|| add(a, mul(u, t)))
}

/// The signed area of a closed polygon: above zero when it runs counterclockwise.
pub fn area(p: &[P]) -> f64 {
    let n = p.len();
    (0..n).map(|i| cross(p[i], p[(i + 1) % n])).sum::<f64>() / 2.0
}

/// The point is inside the closed polygon.
pub fn inside(p: P, poly: &[P]) -> bool {
    let n = poly.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

/// One move of the program in the plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Elem {
    Line {
        a: P,
        b: P,
    },
    /// From angle `a0` through `sweep` (above zero is counterclockwise); the radius goes from
    /// `r0` to `r1`, which are the same but for the rounding of the program's numbers.
    Arc {
        c: P,
        r0: f64,
        r1: f64,
        a0: f64,
        sweep: f64,
    },
}

fn on(c: P, r: f64, ang: f64) -> P {
    [c[0] + r * ang.cos(), c[1] + r * ang.sin()]
}

impl Elem {
    pub fn start(&self) -> P {
        match *self {
            Elem::Line { a, .. } => a,
            Elem::Arc { c, r0, a0, .. } => on(c, r0, a0),
        }
    }

    pub fn end(&self) -> P {
        match *self {
            Elem::Line { b, .. } => b,
            Elem::Arc {
                c, r1, a0, sweep, ..
            } => on(c, r1, a0 + sweep),
        }
    }

    /// The direction of travel at the start and at the end.
    pub fn tangents(&self) -> [P; 2] {
        match *self {
            Elem::Line { a, b } => [unit(a, b); 2],
            Elem::Arc { a0, sweep, .. } => [a0, a0 + sweep].map(|t| {
                let s = sweep.signum();
                [-t.sin() * s, t.cos() * s]
            }),
        }
    }

    /// The element moved `r` to its left (or, below zero, to its right). `None` when an arc is
    /// too tight for that.
    pub fn offset(&self, r: f64) -> Option<Elem> {
        match *self {
            Elem::Line { a, b } => {
                let n = mul(left(unit(a, b)), r);
                Some(Elem::Line {
                    a: add(a, n),
                    b: add(b, n),
                })
            }
            Elem::Arc {
                c,
                r0,
                r1,
                a0,
                sweep,
            } => {
                // The left of a counterclockwise arc is the side of its centre.
                let d = -r * sweep.signum();
                let (r0, r1) = (r0 + d, r1 + d);
                (r0 > 1e-6 && r1 > 1e-6).then_some(Elem::Arc {
                    c,
                    r0,
                    r1,
                    a0,
                    sweep,
                })
            }
        }
    }

    /// The element as points, its start and end included; an arc's chords are within `chord` of it.
    pub fn points(&self, chord: f64) -> Vec<P> {
        match *self {
            Elem::Line { a, b } => vec![a, b],
            Elem::Arc {
                c,
                r0,
                r1,
                a0,
                sweep,
            } => {
                let r = r0.max(r1);
                let step = if r <= chord {
                    TAU / 8.0
                } else {
                    2.0 * (1.0 - chord / r).acos()
                };
                let n = ((sweep.abs() / step).ceil() as usize).clamp(1, 100_000);
                (0..=n)
                    .map(|k| {
                        let f = k as f64 / n as f64;
                        on(c, r0 + (r1 - r0) * f, a0 + sweep * f)
                    })
                    .collect()
            }
        }
    }
}

/// How an arc block gives its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Centre {
    R(f64),
    At(P),
}

/// The arc from `s` to `e`; an arc with a centre that ends where it starts is a full circle.
pub fn arc(s: P, e: P, centre: Centre, ccw: bool) -> Result<Elem, String> {
    let c = match centre {
        Centre::At(c) => c,
        Centre::R(r) => {
            let chord = dist(s, e);
            if chord < 1e-9 {
                return Err(t("sheet.geom.arc_cannot_full_circle").into());
            }
            let h2 = r * r - chord * chord / 4.0;
            if h2 < -(1e-4 * r.abs()).max(1e-6) {
                return Err(tr!(
                    "sheet.geom.less_half_distance_end",
                    r = f4(r.abs()),
                    half = f4(chord / 2.0)
                ));
            }
            // The centre is left of the chord for a short counterclockwise arc; a negative R
            // (the long arc) and a clockwise arc each change the side.
            let side = if ccw == (r > 0.0) { 1.0 } else { -1.0 };
            let mid = mul(add(s, e), 0.5);
            add(mid, mul(left(unit(s, e)), side * h2.max(0.0).sqrt()))
        }
    };
    let (r0, r1) = (dist(s, c), dist(e, c));
    if r0 < 1e-9 || r1 < 1e-9 {
        return Err(t("sheet.geom.arc_no_radius").into());
    }
    let ang = |p: P| (p[1] - c[1]).atan2(p[0] - c[0]);
    let a0 = ang(s);
    let turn = if ccw { ang(e) - a0 } else { a0 - ang(e) }.rem_euclid(TAU);
    let full = matches!(centre, Centre::At(_)) && dist(s, e) < 1e-9;
    let sweep = if full || turn < 1e-12 { TAU } else { turn };
    Ok(Elem::Arc {
        c,
        r0,
        r1,
        a0,
        sweep: if ccw { sweep } else { -sweep },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcs_by_centre_and_by_radius_agree() {
        let by_c = arc([10.0, 0.0], [0.0, 10.0], Centre::At([0.0, 0.0]), true).unwrap();
        let by_r = arc([10.0, 0.0], [0.0, 10.0], Centre::R(10.0), true).unwrap();
        for (p, q) in by_c.points(CHORD_MM).iter().zip(by_r.points(CHORD_MM)) {
            assert!(dist(*p, q) < 1e-9);
        }
        let long = arc([10.0, 0.0], [0.0, 10.0], Centre::R(-10.0), true).unwrap();
        assert!(matches!(long, Elem::Arc { sweep, .. } if (sweep - 1.5 * TAU / 2.0).abs() < 1e-9));
        assert!(arc([0.0, 0.0], [0.0, 0.0], Centre::R(5.0), true).is_err());
        assert!(arc([0.0, 0.0], [20.0, 0.0], Centre::R(5.0), true).is_err());
    }

    #[test]
    fn a_circle_goes_round_and_its_offset_is_on_the_left() {
        let c = arc([10.0, 0.0], [10.0, 0.0], Centre::At([0.0, 0.0]), true).unwrap();
        assert!((area(&c.points(CHORD_MM)) - 100.0 * TAU / 2.0).abs() < 0.2);
        let Some(Elem::Arc { r0, .. }) = c.offset(1.0) else {
            panic!("no offset")
        };
        assert!((r0 - 9.0).abs() < 1e-12);
        assert_eq!(c.offset(10.0), None);
    }
}
