//! Cutter compensation geometry (G41/G42 in the XY plane): the path of the tool centre beside a
//! programmed line or arc, and the joint between two such paths at a corner.
//! Provenance: plane geometry of parallel curves (a line moved sideways, a circle with a larger or
//! smaller radius, the intersections of lines and circles), as in any machine-tool handbook; the
//! side that G41 and G42 take is in ncfacts (`linuxcnc` G41/G42 p.950, `haas-ngc-mill` p.249). Our
//! own code (#1).

use std::f64::consts::{PI, TAU};

/// A point of the XY plane (mm).
pub type P2 = [f64; 2];

/// Two elements whose directions differ by less than this (rad) at their joint count as tangent:
/// the tool goes straight from the end of the first offset to the start of the second. At an
/// inside joint that cuts at most `r * (1 - cos(TANGENT))` too deep, 0.0000125 of the radius.
pub const TANGENT: f64 = 0.005;

/// A length (mm) below which two points are one.
const SAME: f64 = 1e-7;

/// The side of the programmed path that the tool centre is on, seen along the travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// G41.
    Left,
    /// G42.
    Right,
}

/// One element of a path in the XY plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Path {
    Line {
        a: P2,
        b: P2,
    },
    /// An arc about `c` that starts at the angle `a0` (rad) and turns by `sweep` (rad, positive is
    /// counter-clockwise, more than a turn is allowed). The radius goes from `r0` to `r1`: a
    /// program may give an end that is a little off the circle.
    Arc {
        c: P2,
        r0: f64,
        r1: f64,
        a0: f64,
        sweep: f64,
    },
}

/// What happens between two offset elements at a corner of the programmed path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Joint {
    /// The first offset ends at its parameter `ta` and the second starts at its `tb`. At an inside
    /// corner both are the one point where the offsets cross.
    Meet { ta: f64, tb: f64 },
    /// An outside corner: the first offset runs to its end, the tool centre goes around the corner
    /// on this arc (its centre is the corner, its radius the compensation radius), and the second
    /// offset starts at its start. The tool stays on the corner and cuts nothing beyond it.
    Round(Path),
}

fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The distance between two points.
pub fn dist(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Most chords of one arc. An arc that needs more (a helix of hundreds of turns) is refused: longer
/// chords would leave the arc by more than the chord tolerance.
const MAX_CHORDS: usize = 100_000;

impl Path {
    /// The number of straight moves for this part (0 to 1) of the path, each at most `chord_mm`
    /// from it. More than [`MAX_CHORDS`], or a tolerance that is not above zero, is an error.
    pub(crate) fn chords(&self, part: f64, chord_mm: f64) -> Result<usize, String> {
        let Path::Arc { r0, r1, sweep, .. } = *self else {
            return Ok(1);
        };
        let above_zero = chord_mm > 0.0; // false for a NaN too
        if !above_zero {
            return Err("the chord tolerance is not above zero: the arc is not simulated".into());
        }
        let r = r0.max(r1);
        let step = if r <= chord_mm {
            TAU / 8.0
        } else {
            2.0 * (1.0 - chord_mm / r).acos()
        };
        let count = ((sweep.abs() * part / step).ceil() as usize).max(1);
        if count > MAX_CHORDS {
            return Err(format!(
                "the arc needs more than {MAX_CHORDS} chords to stay within {chord_mm} mm of it: not simulated"
            ));
        }
        Ok(count)
    }

    /// The path with its radii `by` times as large, to count its chords.
    pub(crate) fn grown(mut self, by: f64) -> Path {
        if let Path::Arc { r0, r1, .. } = &mut self {
            (*r0, *r1) = (*r0 * by, *r1 * by);
        }
        self
    }

    /// The point at `t`, from 0 (the start) to 1 (the end).
    pub fn point(&self, t: f64) -> P2 {
        match *self {
            Path::Line { a, b } => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            Path::Arc {
                c,
                r0,
                r1,
                a0,
                sweep,
            } => {
                let (ang, r) = (a0 + sweep * t, r0 + (r1 - r0) * t);
                [c[0] + r * ang.cos(), c[1] + r * ang.sin()]
            }
        }
    }

    pub fn start(&self) -> P2 {
        self.point(0.0)
    }

    pub fn end(&self) -> P2 {
        self.point(1.0)
    }

    /// The length of the travel (mm).
    pub fn length(&self) -> f64 {
        match *self {
            Path::Line { a, b } => dist(a, b),
            Path::Arc { r0, r1, sweep, .. } => sweep.abs() * r0.max(r1),
        }
    }

    /// The unit direction of travel at `t`. A line of no length has none: [`Path::offset`]
    /// refuses it first.
    pub fn dir(&self, t: f64) -> P2 {
        match *self {
            Path::Line { a, b } => {
                let l = dist(a, b);
                [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
            }
            Path::Arc { a0, sweep, .. } => {
                let (ang, s) = (a0 + sweep * t, sweep.signum());
                [-s * ang.sin(), s * ang.cos()]
            }
        }
    }

    /// The path of the tool centre: this element moved by `r` to `side`. An arc that curves
    /// towards the tool gets a smaller radius, and is refused when its radius is not larger than
    /// `r`: the tool does not fit in it.
    pub fn offset(&self, side: Side, r: f64) -> Result<Path, String> {
        if self.length() < SAME {
            return Err("a move with no travel in X or Y while compensation is on".into());
        }
        match *self {
            Path::Line { a, b } => {
                let d = self.dir(0.0);
                // The left of a direction is that direction turned a quarter counter-clockwise.
                let n = match side {
                    Side::Left => [-d[1] * r, d[0] * r],
                    Side::Right => [d[1] * r, -d[0] * r],
                };
                Ok(Path::Line {
                    a: [a[0] + n[0], a[1] + n[1]],
                    b: [b[0] + n[0], b[1] + n[1]],
                })
            }
            Path::Arc {
                c,
                r0,
                r1,
                a0,
                sweep,
            } => {
                // The centre of a counter-clockwise arc is on its left.
                let inside = (sweep > 0.0) == (side == Side::Left);
                let by = if inside { -r } else { r };
                if r0.min(r1) + by < 1e-6 {
                    return Err(format!(
                        "an inside arc of radius {:.4} mm is not larger than the compensation radius {r:.4} mm: the tool would gouge",
                        r0.min(r1)
                    ));
                }
                Ok(Path::Arc {
                    c,
                    r0: r0 + by,
                    r1: r1 + by,
                    a0,
                    sweep,
                })
            }
        }
    }

    /// Where `p` is on the element (0 to 1), or `None` when it is off it. On an arc of a full
    /// turn or more a point is passed more than once: `last` takes the last pass, else the first.
    pub fn param(&self, p: P2, last: bool) -> Option<f64> {
        match *self {
            Path::Line { a, b } => {
                let d = sub(b, a);
                let l2 = dot(d, d);
                let (t, tol) = (dot(sub(p, a), d) / l2, SAME / l2.sqrt());
                (t >= -tol && t <= 1.0 + tol).then(|| t.clamp(0.0, 1.0))
            }
            Path::Arc {
                c,
                r0,
                r1,
                a0,
                sweep,
            } => {
                let (span, tol) = (sweep.abs(), SAME / r0.max(r1));
                let ang = (p[1] - c[1]).atan2(p[0] - c[0]);
                let mut d = ((ang - a0) * sweep.signum()).rem_euclid(TAU);
                if d > TAU - tol {
                    d -= TAU;
                }
                if last && d <= span + tol {
                    d += ((span + tol - d) / TAU).floor() * TAU;
                }
                (d <= span + tol).then(|| (d / span).clamp(0.0, 1.0))
            }
        }
    }
}

/// The points where the line through `a` along the unit direction `d` meets the circle.
fn line_circle(a: P2, d: P2, c: P2, r: f64) -> Vec<P2> {
    let along = dot(sub(c, a), d);
    let foot = [a[0] + d[0] * along, a[1] + d[1] * along];
    let h2 = r * r - dist(foot, c).powi(2);
    if h2 < -SAME {
        return Vec::new();
    }
    let h = h2.max(0.0).sqrt();
    vec![
        [foot[0] + d[0] * h, foot[1] + d[1] * h],
        [foot[0] - d[0] * h, foot[1] - d[1] * h],
    ]
}

/// The points where the end of `a` and the start of `b` cross, as whole lines and circles.
fn crossings(a: &Path, b: &Path) -> Vec<P2> {
    match (*a, *b) {
        (Path::Line { a: p, .. }, Path::Line { a: q, .. }) => {
            let (d, e) = (a.dir(1.0), b.dir(0.0));
            let den = cross(d, e);
            if den.abs() < 1e-12 {
                return Vec::new();
            }
            let t = cross(sub(q, p), e) / den;
            vec![[p[0] + d[0] * t, p[1] + d[1] * t]]
        }
        (Path::Line { a: p, .. }, Path::Arc { c, r0, .. }) => line_circle(p, a.dir(0.0), c, r0),
        (Path::Arc { c, r1, .. }, Path::Line { a: q, .. }) => line_circle(q, b.dir(0.0), c, r1),
        (Path::Arc { c: c1, r1, .. }, Path::Arc { c: c2, r0, .. }) => {
            let d = dist(c1, c2);
            if d < SAME {
                return Vec::new();
            }
            // The common chord is at right angles to the line of centres, `along` from `c1`.
            let u = [(c2[0] - c1[0]) / d, (c2[1] - c1[1]) / d];
            let along = (d * d + r1 * r1 - r0 * r0) / (2.0 * d);
            let foot = [c1[0] + u[0] * along, c1[1] + u[1] * along];
            line_circle(foot, [-u[1], u[0]], c1, r1)
        }
    }
}

/// The joint between `prev` and `next`, two programmed elements that share a corner, for their
/// offsets `po` and `no` to `side` by `r`. An inside corner whose offsets do not cross on both
/// elements is refused: the tool does not fit, and a path there would gouge.
pub fn joint(
    prev: &Path,
    next: &Path,
    side: Side,
    r: f64,
    po: &Path,
    no: &Path,
) -> Result<Joint, String> {
    let (u, v) = (prev.dir(1.0), next.dir(0.0));
    // Positive is a turn to the left.
    let turn = cross(u, v).atan2(dot(u, v));
    if turn.abs() < TANGENT {
        return Ok(Joint::Meet { ta: 1.0, tb: 0.0 });
    }
    if turn.abs() > PI - TANGENT {
        return Err("the path turns back on itself while compensation is on".into());
    }
    let corner = prev.end();
    // A compensation radius of zero (a `comp=0` tool): the offsets are the programmed elements
    // themselves, so they meet at the corner, inside or outside; no arc goes around it.
    if r < SAME {
        return Ok(Joint::Meet { ta: 1.0, tb: 0.0 });
    }
    if (turn < 0.0) == (side == Side::Left) {
        // The path turns away from the tool: an outside corner.
        let from = po.end();
        return Ok(Joint::Round(Path::Arc {
            c: corner,
            r0: r,
            r1: r,
            a0: (from[1] - corner[1]).atan2(from[0] - corner[0]),
            sweep: turn,
        }));
    }
    let on_both = |p: P2| Some((po.param(p, true)?, no.param(p, false)?, dist(p, corner)));
    let best = crossings(po, no)
        .into_iter()
        .filter_map(on_both)
        .min_by(|a, b| a.2.total_cmp(&b.2));
    match best {
        Some((ta, tb, _)) => Ok(Joint::Meet { ta, tb }),
        None => Err(format!(
            "an inside corner has no room for the compensation radius {r:.4} mm: the tool would gouge"
        )),
    }
}

#[cfg(test)]
#[path = "comp_tests.rs"]
mod tests;
