//! A tool so small that no column of the grid may be under it (#118): its moves in the stock would
//! cut nothing and meet nothing, and the report would look right. One error for each such tool.
//! Provenance: our own check.

use std::collections::BTreeMap;

use crate::catalog::tr;
use crate::collision::side;
use crate::dexel::Dexel;
use crate::issue::{Issue, Severity};
use crate::sim::TOUCH_MM;
use crate::thread_hole::too_coarse;
use crate::tools::Tool;

/// The first line where each tool that the grid may not see goes below the stock's top.
#[derive(Debug, Default)]
pub(crate) struct Coarse(BTreeMap<u32, usize>);

impl Coarse {
    pub(crate) fn see(&mut self, line: usize, path: [[f64; 3]; 2], tool: &Tool, dex: &Dexel) {
        if too_coarse(tool.radius(), dex)
            && !self.0.contains_key(&tool.number)
            && dips(path, side(tool.radius()), dex)
        {
            self.0.insert(tool.number, line);
        }
    }

    pub(crate) fn finish(self, cell: f64) -> impl Iterator<Item = Issue> {
        self.0.into_iter().map(move |(tool, line)| Issue {
            line,
            severity: Severity::Error,
            rule: "grid-too-coarse",
            text: tr!("coarse.goes_into_stock_grid", tool = tool, cell = cell),
        })
    }
}

/// The tip goes below the stock's top while a tool of radius `r` reaches the stock in X and Y.
fn dips([p, q]: [[f64; 3]; 2], r: f64, dex: &Dexel) -> bool {
    let Some((s0, s1)) = reaches([p, q], r.max(0.0), dex) else {
        return false;
    };
    let z = |s: f64| p[2] + (q[2] - p[2]) * s;
    z(s0).min(z(s1)) < dex.top - TOUCH_MM
}

/// The part of the move, as fractions of it, where a circle of radius `r` around the tip touches the
/// stock in X and Y. The tip is then in the stock's rectangle with its sides moved out by `r` and its
/// corners round: two rectangles and four circles. That shape has no dent, so the part is one.
fn reaches(path: [[f64; 3]; 2], r: f64, dex: &Dexel) -> Option<(f64, f64)> {
    let ([x0, y0], [x1, y1]) = ([dex.x0, dex.y0], dex.far);
    let wide = in_box(path, [x0 - r, y0], [x1 + r, y1]);
    let deep = in_box(path, [x0, y0 - r], [x1, y1 + r]);
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]];
    let round = corners.map(|c| in_circle(path, c, r));
    let all = [wide, deep].into_iter().chain(round).flatten();
    all.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

fn in_box([p, q]: [[f64; 3]; 2], lo: [f64; 2], hi: [f64; 2]) -> Option<(f64, f64)> {
    let (mut s0, mut s1) = (0.0_f64, 1.0_f64);
    for k in 0..2 {
        let d = q[k] - p[k];
        if d == 0.0 {
            if p[k] < lo[k] || p[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[k] - p[k]) / d, (hi[k] - p[k]) / d);
        (s0, s1) = (s0.max(a.min(b)), s1.min(a.max(b)));
    }
    (s0 <= s1).then_some((s0, s1))
}

fn in_circle([p, q]: [[f64; 3]; 2], c: [f64; 2], r: f64) -> Option<(f64, f64)> {
    let (d, w) = ([q[0] - p[0], q[1] - p[1]], [p[0] - c[0], p[1] - c[1]]);
    let long = d[0].hypot(d[1]);
    if long == 0.0 {
        return (w[0].hypot(w[1]) <= r).then_some((0.0, 1.0));
    }
    // Where the line is nearest to the centre, how near, and how far it is in the circle from there.
    let mid = -(w[0] * d[0] + w[1] * d[1]) / long;
    let near = (w[0] * d[1] - w[1] * d[0]).abs() / long;
    let half = (r * r - near * near).max(0.0).sqrt();
    let (s0, s1) = (
        ((mid - half) / long).max(0.0),
        ((mid + half) / long).min(1.0),
    );
    (near <= r && s0 <= s1).then_some((s0, s1))
}
