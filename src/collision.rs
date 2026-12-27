//! The shank and the holder against the stock that is left at each moment, and every part of the
//! tool against the fixtures (#17). Each straight piece of a move is tested column by column with
//! the times at which the cutter and the part reach and leave the column, so nothing falls between
//! sample points. Provenance: our own geometry on our Z-dexel stock.

use std::collections::BTreeMap;

use crate::body::Part;
use crate::catalog::{f3, names, tr};
use crate::dexel::{Cut, Dexel, ON_RADIUS, lowest};
use crate::fixture::Fixture;
use crate::issue::{Issue, Severity};
use crate::sim::{RunSummary, TOUCH_MM};
use crate::tools::Tool;
use crate::work::{SEARCHED, TESTED};

/// A side contact up to this (mm) is touching: a shank as wide as its cutter runs along the wall
/// that the cutter made, and arcs are cut as chords.
pub const SIDE_MM: f64 = 0.01;

/// Columns along each side of a tile of [`Checker::tiles`].
const TILE: usize = 32;

/// The radius to test a part of radius `r` with: [`SIDE_MM`] less, but not for a tiny part. A
/// contact of exactly [`SIDE_MM`] is touching, also when its rounding is a little more.
pub(crate) fn side(r: f64) -> f64 {
    if r > 2.0 * SIDE_MM {
        r - SIDE_MM - ON_RADIUS
    } else {
        r
    }
}

/// The part reaches past the cutter by [`SIDE_MM`] or more.
fn wide(part: &Part, tool: &Tool) -> bool {
    part.radius >= tool.radius() + SIDE_MM
}

/// A part of the tool goes into something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// `cutter` (fixtures only), or [`Part::what`].
    pub what: &'static str,
    /// How far its lower face is below the top of the material or the fixture.
    pub depth: f64,
    pub at: [f64; 3],
}

/// Sweeps the tools and keeps the deepest hit for each line, tool, part and thing hit.
pub struct Checker<'a> {
    fixtures: &'a [Fixture],
    /// For each tile of columns, a height that none of them is above.
    tiles: Vec<f64>,
    tiles_x: usize,
    /// By line, tool, part and fixture (0: the stock).
    hits: BTreeMap<(usize, u32, &'static str, usize), Hit>,
    /// Columns that a cutter took with its outer [`SIDE_MM`] only, while they stood higher than its
    /// flutes, and what still stands there, as [from, to] heights from low to high: the stock shows
    /// it as cut. When a tool goes further in, also in many small moves, or a wider part of a tool
    /// goes there, it is a hit.
    missed: BTreeMap<usize, Vec<[f64; 2]>>,
    pub(crate) work: u64, // in the units of work.rs
}

impl<'a> Checker<'a> {
    pub fn new(dex: &Dexel, fixtures: &'a [Fixture]) -> Checker<'a> {
        let tiles_x = dex.nx.div_ceil(TILE);
        Checker {
            fixtures,
            tiles: vec![dex.top; tiles_x * dex.ny.div_ceil(TILE)],
            tiles_x,
            hits: BTreeMap::new(),
            missed: BTreeMap::new(),
            work: 0,
        }
    }

    /// Cuts the stock with `tool` from `p0` to `p1`, as [`Dexel::sweep`] does, and keeps what the
    /// rest of the tool hits on the way. The cut also has what the tool takes of the material in
    /// [`Checker::missed`]; the second value is the volume of that, which an earlier cut counted.
    pub fn sweep(
        &mut self,
        dex: &mut Dexel,
        tool: &Tool,
        p0: [f64; 3],
        p1: [f64; 3],
        line: usize,
    ) -> (Cut, f64) {
        let parts = tool.body.parts(tool.radius());
        for (n, f) in self.fixtures.iter().enumerate() {
            for hit in f.hits(tool, &parts, p0, p1) {
                self.keep((line, tool.number, hit.what, n + 1), hit);
            }
        }
        let low = parts.iter().map(|p| p.up).fold(f64::INFINITY, f64::min);
        if self.missed.is_empty() && p0[2].min(p1[2]) + low + TOUCH_MM >= dex.top {
            return (dex.sweep(tool, p0, p1, line as u32), 0.0);
        }
        // In pieces, so that the columns near each piece are few, and only those over the stock.
        let r = (parts.iter().map(|p| p.radius)).fold(tool.radius(), f64::max);
        let Some((s0, s1)) = dex.over_stock(p0, p1, r) else {
            return (Cut::default(), 0.0);
        };
        let len = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
        let n = ((len / r.max(4.0 * dex.cell)).ceil() as usize).max(1);
        let first = ((s0 * n as f64).floor() as usize).saturating_sub(1);
        let last = ((s1 * n as f64).ceil() as usize).saturating_add(1).min(n);
        let at = |k: usize| [0, 1, 2].map(|a| p0[a] + (p1[a] - p0[a]) * (k as f64 / n as f64));
        // The lowest part that is no wider than the cutter.
        let up = (parts.iter().filter(|p| !wide(p, tool))).map(|p| p.up);
        let up = up.fold(f64::INFINITY, f64::min);
        let (mut cut, mut again) = (Cut::default(), 0.0);
        for k in first..last {
            let (q0, q1) = (at(k), at(k + 1));
            self.probe(dex, tool, &parts, [q0, q1], line, true);
            let kept = self.graze(dex, tool, up, [q0, q1]);
            let c = dex.sweep(tool, q0, q1, line as u32);
            self.probe(dex, tool, &parts, [q0, q1], line, false);
            again += kept.volume;
            for c in [kept, c] {
                cut.volume += c.volume;
                cut.wall += c.wall;
                if c.depth > cut.depth {
                    (cut.depth, cut.at) = (c.depth, c.at);
                }
            }
        }
        (cut, again)
    }

    /// Keeps what the rest of `tool` hits from `p0` to `p1`, for a move that removes nothing (a tap
    /// or a thread mill, #16).
    pub fn pass(&mut self, dex: &Dexel, tool: &Tool, p0: [f64; 3], p1: [f64; 3], line: usize) {
        let parts = tool.body.parts(tool.radius());
        for (n, f) in self.fixtures.iter().enumerate() {
            for hit in f.hits(tool, &parts, p0, p1) {
                self.keep((line, tool.number, hit.what, n + 1), hit);
            }
        }
        self.probe(dex, tool, &parts, [p0, p1], line, true);
    }

    fn keep(&mut self, key: (usize, u32, &'static str, usize), hit: Hit) {
        let old = self.hits.entry(key).or_insert(hit);
        if hit.depth > old.depth {
            *old = hit;
        }
    }

    /// Keeps [`Checker::missed`] right for a piece of a move that the cutter is about to cut. `up` is
    /// the height above the tip from which nothing of the tool's own width cuts. Returns what the
    /// cutter takes of the material that the stock does not show, by the rule of [`Dexel::sweep`]
    /// (the full radius).
    fn graze(&mut self, dex: &Dexel, tool: &Tool, up: f64, [q0, q1]: [[f64; 3]; 2]) -> Cut {
        let mut cut = Cut::default();
        // A column that is cut down to the stock bottom has no material left.
        let floor = (q0[2].min(q1[2]) + up).max(dex.bottom) + TOUCH_MM;
        if self.missed.is_empty() && floor >= dex.top {
            return cut;
        }
        let r = tool.radius();
        // A tool that goes straight up goes no further into a wall: what its flutes take there is
        // no cut to report. What stands above its flutes at the top of the move stays in `missed`.
        let lift = q1[2] > q0[2] && (q1[0] - q0[0]).hypot(q1[1] - q0[1]) < 1e-9;
        let along = |k: usize| dex.span(q0[k].min(q1[k]) - r, q0[k].max(q1[k]) + r, k);
        let (columns, rows) = (along(0), along(1));
        self.work += (columns.len() * rows.len()) as u64;
        for j in rows {
            for i in columns.clone() {
                let k = j * dex.nx + i;
                let kept = self.missed.contains_key(&k);
                if !kept && dex.h[k] <= floor {
                    continue;
                }
                self.work += SEARCHED;
                let (x, y) = dex.centre(i, j);
                let reach = within(q0, q1, [x, y], r);
                let (Some((c, d)), Some(low)) = (reach, lowest(tool, q0, q1, x, y)) else {
                    continue;
                };
                // The flutes take what is between `low` and `high`. A tool that goes further in than
                // a graze takes all: what is above its flutes is a hit of its own.
                let low = low.max(dex.bottom);
                let deep = within(q0, q1, [x, y], side(r)).is_some();
                let high = if deep {
                    f64::INFINITY
                } else {
                    let tip = |s: f64| q0[2] + (q1[2] - q0[2]) * s;
                    (tip(c).max(tip(d)) + up).max(low)
                };
                let old = self.missed.remove(&k).unwrap_or_default();
                let mut left = Vec::new();
                let mut keep = |from: f64, to: f64| {
                    if to - from > TOUCH_MM {
                        left.push([from, to]);
                    }
                };
                // The stock's own sweep counts this as cut.
                keep(high, dex.h[k]);
                for [from, to] in old {
                    let taken = to.min(high) - from.max(low);
                    if taken <= TOUCH_MM {
                        keep(from, to);
                        continue;
                    }
                    if deep || !lift {
                        cut.volume += taken * dex.cell * dex.cell;
                        if to.min(high) - low > cut.depth {
                            (cut.depth, cut.at) = (to.min(high) - low, [x, y, low]);
                        }
                    }
                    keep(from, low);
                    keep(high, to);
                }
                if !left.is_empty() {
                    self.missed.insert(k, left);
                }
            }
        }
        cut
    }

    /// Tests the parts over one piece of a move, with the stock as it is before the cutter's pass
    /// over it (`before`) or after it.
    fn probe(
        &mut self,
        dex: &Dexel,
        tool: &Tool,
        parts: &[Part],
        [q0, q1]: [[f64; 3]; 2],
        line: usize,
        before: bool,
    ) {
        for part in parts {
            // What stands higher than a part in the way of the cutter is not cut, also when the part
            // is thinner than the cutter.
            let wide = wide(part, tool);
            let r = side(part.radius).max(side(tool.radius()));
            // A column that is cut down to the stock bottom has no material left.
            let floor = (q0[2].min(q1[2]) + part.up).max(dex.bottom) + TOUCH_MM;
            let along = |k: usize| dex.span(q0[k].min(q1[k]) - r, q0[k].max(q1[k]) + r, k);
            let (columns, rows) = (along(0), along(1));
            if floor >= dex.top || columns.is_empty() || rows.is_empty() {
                continue;
            }
            let mut worst: Option<Hit> = None;
            let mut look = |i: usize, j: usize, h: f64| {
                let (x, y) = dex.centre(i, j);
                let low = lowest_tip(q0, q1, [x, y], r, tool.radius(), before);
                if let Some(z) = low.map(|z| z + part.up)
                    && h - z > worst.map_or(TOUCH_MM, |w| w.depth)
                {
                    worst = Some(Hit {
                        what: part.what,
                        depth: h - z,
                        at: [x, y, z],
                    });
                }
            };
            // The stock shows these as cut, but they still stand, for each tool. Behind the cutter
            // only a wider part is over a column.
            if (before || wide) && !self.missed.is_empty() {
                for j in rows.clone() {
                    let row = j * dex.nx;
                    for (&k, stands) in (self.missed).range(row + columns.start..row + columns.end)
                    {
                        self.work += TESTED;
                        if let Some(&[_, h]) = stands.last() {
                            look(k - row, j, h);
                        }
                    }
                }
            }
            for tj in rows.start / TILE..=(rows.end - 1) / TILE {
                for ti in columns.start / TILE..=(columns.end - 1) / TILE {
                    let t = tj * self.tiles_x + ti;
                    self.work += 1;
                    if self.tiles[t] <= floor {
                        continue;
                    }
                    self.work += TESTED * (TILE * TILE) as u64;
                    let mut top = f64::NEG_INFINITY;
                    for j in tj * TILE..((tj + 1) * TILE).min(dex.ny) {
                        for i in ti * TILE..((ti + 1) * TILE).min(dex.nx) {
                            let h = dex.h[j * dex.nx + i];
                            top = top.max(h);
                            if h > floor {
                                look(i, j, h);
                            }
                        }
                    }
                    // A column only gets lower, so this bound stays right.
                    self.tiles[t] = top;
                }
            }
            if let Some(hit) = worst {
                self.keep((line, tool.number, part.what, 0), hit);
            }
        }
    }

    /// The findings, counted in `sum`: one error for each line, tool, part and thing hit.
    pub fn finish(self, sum: &mut RunSummary) -> Vec<Issue> {
        let mut out = Vec::new();
        for ((line, tool, what, fixture), hit) in self.hits {
            let [x, y, z] = hit.at;
            let at = tr!("collision.place", x = f3(x), y = f3(y), z = f3(z));
            let (rule, count, text) = match (fixture, what) {
                (0, "shank") => (
                    "shank-into-stock",
                    &mut sum.shank_into_stock,
                    tr!(
                        "collision.material_goes_above_flutes",
                        tool = tool,
                        depth = f3(hit.depth),
                        at = at
                    ),
                ),
                (0, _) => (
                    "holder-into-stock",
                    &mut sum.holder_into_stock,
                    tr!(
                        "collision.goes_into_stock",
                        tool = tool,
                        what = names::part(what),
                        depth = f3(hit.depth),
                        at = at
                    ),
                ),
                (n, _) => (
                    "fixture-hit",
                    &mut sum.fixture_hits,
                    tr!(
                        "collision.goes_into_fixture_below",
                        tool = tool,
                        what = names::part(what),
                        n = n,
                        depth = f3(hit.depth),
                        at = at
                    ),
                ),
            };
            *count += 1;
            out.push(Issue {
                line,
                severity: Severity::Error,
                rule,
                text,
            });
        }
        out
    }
}

/// When (as fractions of the move) a column is within `r` of the axis of a tool that moves from
/// `q0` to `q1`.
fn within(q0: [f64; 3], q1: [f64; 3], [x, y]: [f64; 2], r: f64) -> Option<(f64, f64)> {
    let (ux, uy) = (q1[0] - q0[0], q1[1] - q0[1]);
    let (wx, wy) = (x - q0[0], y - q0[1]);
    let (uu, ww) = (ux * ux + uy * uy, wx * wx + wy * wy);
    if uu < 1e-18 {
        return (ww <= r * r).then_some((0.0, 1.0));
    }
    let wu = wx * ux + wy * uy;
    let disc = wu * wu - uu * (ww - r * r);
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let (a, b) = (((wu - root) / uu).max(0.0), ((wu + root) / uu).min(1.0));
    (a <= b).then_some((a, b))
}

/// The lowest tip height while a part of radius `r` is over the column and the cutter (radius
/// `cutter`) has not reached it yet (`before`) or has left it. While the cutter is over a column,
/// the material there is below the flutes, so only its first contact counts: what stands higher
/// then is not cut. A column that the cutter never reaches is tested once, before.
fn lowest_tip(
    q0: [f64; 3],
    q1: [f64; 3],
    column: [f64; 2],
    r: f64,
    cutter: f64,
    before: bool,
) -> Option<f64> {
    let (a, b) = within(q0, q1, column, r)?;
    let z = |s: f64| q0[2] + (q1[2] - q0[2]) * s;
    match (within(q0, q1, column, cutter), before) {
        (None, true) => Some(z(a).min(z(b))),
        (None, false) => None,
        (Some((c, _)), true) if c < a => Some(z(c)),
        (Some((c, _)), true) => Some(z(a).min(z(c))),
        (Some((_, d)), false) => (d < b).then(|| z(d).min(z(b))),
    }
}

#[cfg(test)]
#[path = "collision_tests.rs"]
mod tests;
