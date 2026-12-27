//! A tool against a cylinder that lies along X (the chuck, the tailstock), and the room that a tool
//! leaves for the circle that a turn sweeps. The tool stands upright and has no upper end, as in
//! `collision.rs`. How far a part of the tool is over the cylinder is convex along a straight move, so
//! the deepest place is found by a search, not at sample points.
//! Provenance: our own geometry.

use crate::body::Part;
use crate::collision::{Hit, side};
use crate::fixture::{argmin, edge};
use crate::sim::TOUCH_MM;
use crate::tools::{Shape, Tool};

/// A cylinder about a line along X, from `x[0]` to `x[1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lying {
    pub x: [f64; 2],
    /// Y and Z of its line.
    pub line: [f64; 2],
    pub radius: f64,
}

/// The steps in which a cutter that is not flat is taken, each as wide as its widest place.
const SLICES: usize = 32;

/// The parts of the tool that can hit something, the cutter first.
pub(crate) fn parts(tool: &Tool) -> Vec<Part> {
    let cutter = Part {
        what: "cutter",
        radius: tool.radius(),
        up: 0.0,
    };
    let mut all = vec![cutter];
    all.extend(tool.body.parts(tool.radius()));
    all
}

impl Lying {
    /// The deepest that each part of the tool goes into the cylinder from `p0` to `p1`.
    pub fn hits(&self, tool: &Tool, parts: &[Part], p0: [f64; 3], p1: [f64; 3]) -> Vec<Hit> {
        let mut out = Vec::new();
        for part in parts {
            let hit = self.hit(part, p0, p1);
            let flat = matches!(
                tool.shape,
                Shape::Flat | Shape::Tap(_) | Shape::ThreadMill(_)
            );
            if part.what != "cutter" || flat || hit.is_none() {
                out.extend(hit);
                continue;
            }
            // Its thin end may still be beside the cylinder.
            let r = tool.radius();
            let slices = (0..SLICES).filter_map(|k| {
                let at = |k: usize| r * k as f64 / SLICES as f64;
                let slice = Part {
                    radius: at(k + 1),
                    up: tool.profile(at(k))?,
                    ..*part
                };
                self.hit(&slice, p0, p1)
            });
            out.extend(slices.max_by(|a, b| a.depth.total_cmp(&b.depth)));
        }
        out
    }

    fn hit(&self, part: &Part, p0: [f64; 3], p1: [f64; 3]) -> Option<Hit> {
        let ([yc, zc], big) = (self.line, self.radius);
        let r = side(part.radius);
        let apart =
            |k: usize, lo: f64, hi: f64| p0[k].max(p1[k]) < lo - r || p0[k].min(p1[k]) > hi + r;
        if p0[2].min(p1[2]) + part.up + TOUCH_MM >= zc + big
            || apart(0, self.x[0], self.x[1])
            || apart(1, yc - big, yc + big)
        {
            return None;
        }
        let at = |s: f64| [0, 1, 2].map(|k| p0[k] + (p1[k] - p0[k]) * s);
        let past = |v: f64, lo: f64, hi: f64| (lo - v).max(v - hi).max(0.0);
        // From the tool's axis to the cylinder, seen from above.
        let dist = |s: f64| {
            let p = at(s);
            past(p[0], self.x[0], self.x[1]).hypot(past(p[1], yc - big, yc + big))
        };
        let nearest = argmin(0.0, 1.0, dist);
        if dist(nearest) >= r {
            return None;
        }
        let (a, b) = (edge(nearest, 0.0, r, dist), edge(nearest, 1.0, r, dist));
        // The lower face of the part, over the highest place of the cylinder under it.
        let over = |s: f64| {
            let p = at(s);
            let dx = past(p[0], self.x[0], self.x[1]);
            let wide = (r * r - dx * dx).max(0.0).sqrt();
            let dy = ((p[1] - yc).abs() - wide).clamp(0.0, big);
            p[2] + part.up - (zc + (big * big - dy * dy).sqrt())
        };
        let s = argmin(a, b, over);
        let depth = -over(s);
        let p = at(s);
        (depth > TOUCH_MM).then_some(Hit {
            what: part.what,
            depth,
            at: [p[0], p[1], p[2] + part.up],
        })
    }

    /// The room between the cylinder and the nearest part of the tool, while the tool is anywhere over
    /// `x` and `y` and not lower than `low`; below zero the part is inside. With the part.
    pub fn room(
        &self,
        parts: &[Part],
        x: [f64; 2],
        y: [f64; 2],
        low: f64,
    ) -> Option<(f64, &'static str)> {
        let [yc, zc] = self.line;
        let near = parts.iter().filter_map(|p| {
            if x[1] + p.radius <= self.x[0] || x[0] - p.radius >= self.x[1] {
                return None;
            }
            let dy = (y[0] - p.radius - yc).max(yc - y[1] - p.radius).max(0.0);
            let dz = (low + p.up - zc).max(0.0);
            Some((dy.hypot(dz) - self.radius, p.what))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::parse_table;

    const CHUCK: Lying = Lying {
        x: [-1000.0, 0.0],
        line: [0.0, 0.0],
        radius: 40.0,
    };

    fn hits(table: &str, p0: [f64; 3], p1: [f64; 3]) -> Vec<(&'static str, f64)> {
        let tool = &parse_table(table).unwrap()[&1];
        let all = CHUCK.hits(tool, &parts(tool), p0, p1);
        all.iter().map(|h| (h.what, h.depth)).collect()
    }

    #[test]
    fn a_flat_tool_beside_and_over_the_chuck() {
        // 3 mm from the face, and 0.02 mm nearer; the face is at X0 and its top at Z40.
        assert_eq!(hits("1 flat 6", [3.0, 0.0, 9.0], [50.0, 0.0, 9.0]), []);
        let near = hits("1 flat 6", [2.98, 0.0, 9.0], [50.0, 0.0, 9.0]);
        assert_eq!(near.len(), 1);
        assert!((near[0].1 - 31.0).abs() < 1e-6, "{near:?}");
        // Over it at Y24: the nearest of its columns is at Y21.01, where the chuck is 34.04 high.
        let side = hits("1 flat 6", [-9.0, 24.0, 30.0], [-9.0, 24.0, 30.0]);
        let top = (1600.0 - 21.01f64 * 21.01).sqrt();
        assert!((side[0].1 - (top - 30.0)).abs() < 1e-3, "{side:?}");
        // A move that only crosses its edge between its ends: it is at X0.3 where Y is 36.
        let crossing = hits("1 flat 6", [10.0, -1.0, 9.0], [-6.0, 60.0, 9.0]);
        assert_eq!(crossing.len(), 1);
    }

    #[test]
    fn the_end_of_a_ball_is_thin_and_a_holder_is_wide() {
        // The tip is 1 mm below the top, where the ball is sqrt(9 - 4) = 2.236 mm wide.
        assert_eq!(hits("1 ball 6", [2.4, 0.0, 39.0], [9.0, 0.0, 39.0]), []);
        // 2 mm beside the face it is 3 - sqrt(5) = 0.764 mm up: 0.236 mm deep, and a slice more.
        let ball = hits("1 ball 6", [2.0, 0.0, 39.0], [9.0, 0.0, 39.0]);
        assert!(ball[0].1 > 0.236 && ball[0].1 < 0.3, "{ball:?}");
        assert_eq!(
            hits("1 flat 6", [2.0, 0.0, 39.0], [9.0, 0.0, 39.0]).len(),
            1
        );
        let held = "1 flat 6 flute=12 stickout=20 holder=30x40";
        let hit = hits(held, [10.0, 0.0, 9.0], [50.0, 0.0, 9.0]);
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].0, "holder");
        assert!((hit[0].1 - 11.0).abs() < 1e-6, "{hit:?}");
    }

    #[test]
    fn the_room_for_a_turn_counts_what_is_beside_the_bar() {
        let tool = &parse_table("1 flat 6 flute=12 stickout=20 holder=30x40").unwrap()[&1];
        let bar = Lying {
            x: [0.0, 100.0],
            line: [0.0, 0.0],
            radius: 14.0,
        };
        let room = |x: f64, y: f64, z: f64| bar.room(&parts(tool), [x; 2], [y; 2], z);
        assert_eq!(room(50.0, 0.0, 16.0), Some((2.0, "cutter")));
        assert_eq!(room(120.0, 0.0, -9.0), None);
        // Beside it and low: 17 mm less the radius touches, and the holder is wider.
        assert_eq!(room(50.0, 17.0, -30.0), Some((-12.0, "holder")));
        assert_eq!(room(50.0, 29.0, -30.0), Some((0.0, "holder")));
    }
}
