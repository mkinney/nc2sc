//! The stock as a Z-dexel grid (one material column per XY cell, from the stock bottom up to its
//! top) and the sweep of a tool along a straight move, which lowers each column to the tool's
//! lower envelope. Exact for flat tools and level moves; a convex minimisation along the move for
//! the others. Provenance: our own code; the Z-map / dexel idea is public textbook knowledge.

use crate::catalog::{t, tr};
use serde::Serialize;

use crate::below::Below;
use crate::edges::{Edge, Edges};
use crate::tools::{Shape, Tool};
use crate::work::{PIECE, SEARCHED, TESTED};

/// A box of stock in work coordinates (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stock {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// Most cells a grid may have (memory: 16 bytes a cell).
pub const MAX_CELLS: usize = 40_000_000;

#[derive(Debug, Clone)]
pub struct Dexel {
    pub x0: f64,
    pub y0: f64,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// How many columns along X and Y have their centre inside the stock. When the cell does not
    /// divide the stock, the last column can be outside it, or have its centre on its side.
    pub inside: [usize; 2],
    /// The stock's own far side in X and Y; the last column can go past it.
    pub far: [f64; 2],
    pub bottom: f64,
    pub top: f64,
    /// Top of the material of each column (row-major, `j * nx + i`).
    pub h: Vec<f64>,
    /// The program line that last cut the column (0: never cut).
    pub line: Vec<u32>,
    /// The columns at exactly the radius of a proper cut (#119).
    pub(crate) edges: Edges,
    /// The sweeps from now on are proper cuts: at feed, with the spindle on. Only these fill
    /// `edges`; the run sets it before each move.
    pub(crate) proper: bool,
    /// The work so far, in the units of [`crate::work`].
    pub(crate) work: u64,
    /// The searches along a slope that cut nothing, which `work` does not have (#202).
    pub(crate) idle: u64,
    /// The air under the tops, for a bar that is cut from several sides (#13).
    pub(crate) below: Option<Below>,
}

/// A cell centre this near a limit (in cells) is on it: the rounding of `(v - origin) / cell`.
const ON_LIMIT: f64 = 1e-6;

/// A column this near (mm) to a tool's radius is on it: rounding decides if the tool takes it.
pub(crate) const ON_RADIUS: f64 = 1e-9;

/// The first of `n` cells from `origin` whose centre is at or past `v`: the one rule for which
/// cells are before a limit. The sweep, the features and the check all use it.
fn first_at(origin: f64, cell: f64, n: usize, v: f64) -> usize {
    ((v - origin) / cell - 0.5 - ON_LIMIT)
        .ceil()
        .clamp(0.0, n as f64) as usize
}

/// What one sweep removed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cut {
    pub volume: f64,
    pub depth: f64,
    /// Where the deepest cut of the sweep is (cell centre, new top).
    pub at: [f64; 3],
    /// The part of `volume` that is only the rounding of a wall that a proper cut made: `depth`
    /// leaves it out ([`Edges::has`]).
    pub wall: f64,
}

impl Dexel {
    pub fn new(stock: &Stock, cell: f64) -> Result<Dexel, String> {
        if !(cell.is_finite() && cell > 0.0) {
            return Err(t("dexel.resolution_must_above").into());
        }
        let size = [0, 1, 2].map(|i| stock.max[i] - stock.min[i]);
        if size.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
            return Err(t("dexel.stock_must_size_above").into());
        }
        let nx = (size[0] / cell).ceil() as usize;
        let ny = (size[1] / cell).ceil() as usize;
        if nx.saturating_mul(ny) > MAX_CELLS {
            return Err(tr!(
                "dexel.cells_more_use_coarser",
                nx = nx,
                ny = ny,
                max_cells = MAX_CELLS
            ));
        }
        let mut dexel = Dexel {
            x0: stock.min[0],
            y0: stock.min[1],
            cell,
            nx,
            ny,
            inside: [
                first_at(stock.min[0], cell, nx, stock.max[0]),
                first_at(stock.min[1], cell, ny, stock.max[1]),
            ],
            far: [stock.max[0], stock.max[1]],
            bottom: stock.min[2],
            top: stock.max[2],
            h: Vec::new(),
            line: Vec::new(),
            edges: Edges::default(),
            proper: false,
            work: 0,
            idle: 0,
            below: None,
        };
        let finest = 8.0 * dexel.stl_step();
        if finest.is_nan() || cell < finest {
            return Err(tr!(
                "dexel.cells_too_fine_stock",
                cell = cell,
                finest = finest
            ));
        }
        dexel.h = vec![stock.max[2]; nx * ny];
        dexel.line = vec![0; nx * ny];
        Ok(dexel)
    }

    /// The step between two STL numbers at the grid's farthest corner in X and Y (mm).
    pub(crate) fn stl_step(&self) -> f64 {
        let far = |origin: f64, n: usize| origin.abs().max((origin + n as f64 * self.cell).abs());
        stl_step(far(self.x0, self.nx).max(far(self.y0, self.ny)))
    }

    pub fn centre(&self, i: usize, j: usize) -> (f64, f64) {
        (
            self.x0 + (i as f64 + 0.5) * self.cell,
            self.y0 + (j as f64 + 0.5) * self.cell,
        )
    }

    /// The first cell whose centre is at or past `v` along X (`axis` 0) or Y (1): the cells before
    /// it are the ones that a cut ending at `v` takes.
    pub fn first_at(&self, v: f64, axis: usize) -> usize {
        let (origin, n) = if axis == 0 {
            (self.x0, self.nx)
        } else {
            (self.y0, self.ny)
        };
        first_at(origin, self.cell, n, v)
    }

    /// The cells that a tool from `lo` to `hi` along one axis can reach. The cell at `hi` is one of
    /// them, because its centre can be on the limit; `lowest` decides for each column.
    pub(crate) fn span(&self, lo: f64, hi: f64, axis: usize) -> std::ops::Range<usize> {
        let n = if axis == 0 { self.nx } else { self.ny };
        self.first_at(lo, axis)..(self.first_at(hi, axis) + 1).min(n)
    }

    /// The part of the move from `p0` to `p1`, as fractions of it, where a tool of radius `r` can
    /// reach the stock in X and Y.
    pub(crate) fn over_stock(&self, p0: [f64; 3], p1: [f64; 3], r: f64) -> Option<(f64, f64)> {
        let (mut s0, mut s1) = (0.0_f64, 1.0_f64);
        for (k, (origin, n)) in [(self.x0, self.nx), (self.y0, self.ny)]
            .into_iter()
            .enumerate()
        {
            let (lo, hi) = (origin - r, origin + n as f64 * self.cell + r);
            let d = p1[k] - p0[k];
            if d == 0.0 {
                if p0[k] < lo || p0[k] > hi {
                    return None;
                }
                continue;
            }
            let (a, b) = ((lo - p0[k]) / d, (hi - p0[k]) / d);
            s0 = s0.max(a.min(b));
            s1 = s1.min(a.max(b));
        }
        (s0 <= s1).then_some((s0, s1))
    }

    /// The column over (x, y), or `None` outside the stock.
    pub fn column(&self, x: f64, y: f64) -> Option<usize> {
        let i = ((x - self.x0) / self.cell).floor();
        let j = ((y - self.y0) / self.cell).floor();
        let inside = i >= 0.0 && j >= 0.0 && i < self.nx as f64 && j < self.ny as f64;
        inside.then(|| j as usize * self.nx + i as usize)
    }

    /// The circle of radius `r` around `at` is wholly over the stock itself, not only its grid.
    pub fn holds(&self, at: [f64; 2], r: f64) -> bool {
        let min = [self.x0, self.y0];
        (0..2).all(|k| at[k] - r >= min[k] - 1e-9 && at[k] + r <= self.far[k] + 1e-9)
    }

    /// Sweeps `tool` (tip at the points) from `p0` to `p1` and removes what it passes through.
    /// A tap or a thread mill removes nothing: its thread is checked, not drawn (#16).
    pub fn sweep(&mut self, tool: &Tool, p0: [f64; 3], p1: [f64; 3], line: u32) -> Cut {
        if tool.pitch().is_some() {
            return Cut::default();
        }
        self.pass(tool, p0, p1, Some(line))
    }

    /// The metal that `tool` would pass through, which stays: `depth` and `at` as in a sweep. The
    /// volume means nothing here (a column can count more than once).
    pub fn meets(&mut self, tool: &Tool, p0: [f64; 3], p1: [f64; 3]) -> Cut {
        self.pass(tool, p0, p1, None)
    }

    /// One move; `line` is the line that cuts, or `None` to look and remove nothing.
    fn pass(&mut self, tool: &Tool, p0: [f64; 3], p1: [f64; 3], line: Option<u32>) -> Cut {
        let mut cut = Cut::default();
        if p0[2].min(p1[2]) >= self.top {
            return cut;
        }
        let r = tool.radius();
        let len = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
        let chunk = r.max(4.0 * self.cell);
        let n = ((len / chunk).ceil() as usize).max(1);
        let at = |s: f64| [0, 1, 2].map(|k| p0[k] + (p1[k] - p0[k]) * s);
        // Only the chunks over the stock, so a long move costs no more than the stock is wide. One
        // more on each side covers the rounding.
        let Some((s0, s1)) = self.over_stock(p0, p1, r) else {
            return cut;
        };
        // Outside of the loops, which 3 axes must not pay for.
        let (bar, bottom) = (self.below.is_some() && line.is_some(), self.bottom);
        // Where the lowest point is searched ([`lowest_under`]).
        let slope = !matches!(tool.shape, Shape::Flat) && p0[2] != p1[2] && len > 0.0;
        let first = ((s0 * n as f64).floor() as usize).saturating_sub(1);
        let last = ((s1 * n as f64).ceil() as usize).saturating_add(1).min(n);
        for c in first..last {
            let (sa, sb) = (c as f64 / n as f64, (c + 1) as f64 / n as f64);
            let (q0, q1) = (at(sa), at(sb));
            self.work += PIECE;
            if q0[2].min(q1[2]) >= self.top {
                continue;
            }
            let columns = self.span(q0[0].min(q1[0]) - r, q0[0].max(q1[0]) + r, 0);
            let rows = self.span(q0[1].min(q1[1]) - r, q0[1].max(q1[1]) + r, 1);
            // No point of the tool gets below its tip, so a column that is already this low cannot
            // be cut: most columns under the tool in a pocket, and the test is much cheaper.
            let floor = q0[2].min(q1[2]).max(self.bottom);
            let (mut work, mut idle) = (rows.len() as u64 * columns.len() as u64, 0);
            for j in rows {
                for i in columns.clone() {
                    let k = j * self.nx + i;
                    let old = self.h[k];
                    let high = if bar { self.not_passed(k) } else { old };
                    if high <= floor {
                        continue;
                    }
                    let (x, y) = self.centre(i, j);
                    let edge = || Edge::of(tool, [q0, q1], (x, y), bottom);
                    work += TESTED;
                    let Some(f) = lowest_under(tool, q0, q1, (x, y), high) else {
                        if line.is_some()
                            && self.proper
                            && let Some(edge) = edge()
                        {
                            self.edges.keep(k, edge);
                        }
                        continue;
                    };
                    if slope {
                        *(if f < old { &mut work } else { &mut idle }) += SEARCHED;
                    }
                    let new = f.max(self.bottom);
                    if bar {
                        self.passed(k, new);
                    }
                    if new < old - 1e-9 {
                        let (new, metal) = match &mut self.below {
                            None => (new, old - new),
                            Some(b) if line.is_some() => b.cut(k, old, new, self.bottom),
                            Some(b) => b.look(k, old, new, self.bottom),
                        };
                        let volume = metal * self.cell * self.cell;
                        let wall = line.is_some()
                            && self.edges.at(k)
                            && edge().is_some_and(|e| self.edges.has(k, &e));
                        if let Some(line) = line {
                            self.h[k] = new;
                            self.line[k] = line;
                        }
                        cut.volume += volume;
                        if wall {
                            cut.wall += volume;
                        } else if metal > cut.depth {
                            cut.depth = metal;
                            cut.at = [x, y, new];
                        }
                    }
                }
            }
            self.work += work;
            self.idle += idle;
        }
        cut
    }
}

/// The step between two numbers of a binary STL (32-bit floats) at the size `v` (mm).
pub(crate) fn stl_step(v: f64) -> f64 {
    let v = v.abs() as f32;
    f64::from(v.next_up()) - f64::from(v)
}

/// The lowest point of the tool's lower envelope over the column (x, y) while the tip moves from
/// `q0` to `q1`, or `None` when the tool does not pass over the column.
pub fn lowest(tool: &Tool, q0: [f64; 3], q1: [f64; 3], x: f64, y: f64) -> Option<f64> {
    lowest_under(tool, q0, q1, (x, y), f64::INFINITY)
}

/// [`lowest`] for a column whose top is `old`: where the tool plainly stays above that, any height from
/// `old` up, without the search (#151: most columns under a ball nose are already cut lower).
fn lowest_under(
    tool: &Tool,
    q0: [f64; 3],
    q1: [f64; 3],
    (x, y): (f64, f64),
    old: f64,
) -> Option<f64> {
    let r = tool.radius();
    let (ux, uy, dz) = (q1[0] - q0[0], q1[1] - q0[1], q1[2] - q0[2]);
    let (wx, wy) = (x - q0[0], y - q0[1]);
    let uu = ux * ux + uy * uy;
    let ww = wx * wx + wy * wy;
    if uu < 1e-18 {
        let h = tool.profile(ww.sqrt())?;
        return Some(q0[2].min(q1[2]) + h);
    }
    let wu = wx * ux + wy * uy;
    let disc = wu * wu - uu * (ww - r * r);
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let lo = ((wu - root) / uu).max(0.0);
    let hi = ((wu + root) / uu).min(1.0);
    if lo > hi {
        return None;
    }
    let g = |s: f64| {
        let d = ((wx - s * ux).powi(2) + (wy - s * uy).powi(2))
            .sqrt()
            .min(r);
        q0[2] + s * dz + tool.profile(d).unwrap_or(0.0)
    };
    if matches!(tool.shape, Shape::Flat) {
        return Some(g(lo).min(g(hi)));
    }
    if dz.abs() < 1e-12 {
        return Some(g((wu / uu).clamp(lo, hi)));
    }
    // No point of the move is lower than its lowest tip with the tool at its nearest to the column.
    let s = (wu / uu).clamp(lo, hi);
    let nearest = g(s) - s * dz;
    let bound = nearest + (lo * dz).min(hi * dz);
    if bound >= old {
        return Some(bound);
    }
    // g is convex on [lo, hi]: golden-section search.
    let phi = 0.5 * (5f64.sqrt() - 1.0);
    let (mut a, mut b) = (lo, hi);
    let mut c = b - phi * (b - a);
    let mut d = a + phi * (b - a);
    let (mut gc, mut gd) = (g(c), g(d));
    for _ in 0..48 {
        if gc < gd {
            b = d;
            d = c;
            gd = gc;
            c = b - phi * (b - a);
            gc = g(c);
        } else {
            a = c;
            c = d;
            gc = gd;
            d = a + phi * (b - a);
            gd = g(d);
        }
    }
    Some(gc.min(gd).min(g(lo)).min(g(hi)))
}

#[cfg(test)]
#[path = "dexel_tests.rs"]
mod tests;
