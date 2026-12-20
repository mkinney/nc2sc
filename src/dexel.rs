//! The stock as a Z-dexel grid (one material column per XY cell, from the stock bottom up to its
//! top) and the sweep of a tool along a straight move, which lowers each column to the tool's
//! lower envelope. Exact for flat tools and level moves; a convex minimisation along the move for
//! the others. Provenance: our own code; the Z-map / dexel idea is public textbook knowledge.

use serde::Serialize;

use crate::tools::Tool;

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
    pub bottom: f64,
    pub top: f64,
    /// Top of the material of each column (row-major, `j * nx + i`).
    pub h: Vec<f64>,
    /// The program line that last cut the column (0: never cut).
    pub line: Vec<u32>,
}

/// What one sweep removed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cut {
    pub volume: f64,
    pub depth: f64,
    /// Where the deepest cut of the sweep is (cell centre, new top).
    pub at: [f64; 3],
}

impl Dexel {
    pub fn new(stock: &Stock, cell: f64) -> Result<Dexel, String> {
        if !(cell.is_finite() && cell > 0.0) {
            return Err("the resolution must be above 0".into());
        }
        let size = [0, 1, 2].map(|i| stock.max[i] - stock.min[i]);
        if size.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
            return Err("the stock must have a size above 0 in X, Y and Z".into());
        }
        let nx = (size[0] / cell).ceil() as usize;
        let ny = (size[1] / cell).ceil() as usize;
        if nx.saturating_mul(ny) > MAX_CELLS {
            return Err(format!(
                "{nx} x {ny} cells is more than {MAX_CELLS}: use a coarser --res"
            ));
        }
        Ok(Dexel {
            x0: stock.min[0],
            y0: stock.min[1],
            cell,
            nx,
            ny,
            bottom: stock.min[2],
            top: stock.max[2],
            h: vec![stock.max[2]; nx * ny],
            line: vec![0; nx * ny],
        })
    }

    pub fn centre(&self, i: usize, j: usize) -> (f64, f64) {
        (
            self.x0 + (i as f64 + 0.5) * self.cell,
            self.y0 + (j as f64 + 0.5) * self.cell,
        )
    }

    /// The cell index range whose centres lie within [lo, hi] along X (`axis` 0) or Y (1).
    fn span(&self, lo: f64, hi: f64, axis: usize) -> Option<(usize, usize)> {
        let (origin, n) = if axis == 0 {
            (self.x0, self.nx)
        } else {
            (self.y0, self.ny)
        };
        let a = ((lo - origin) / self.cell - 0.5).ceil().max(0.0);
        let b = ((hi - origin) / self.cell - 0.5).floor();
        if b < 0.0 || a > b || a >= n as f64 {
            return None;
        }
        Some((a as usize, (b as usize).min(n - 1)))
    }

    /// The part of the move from `p0` to `p1`, as fractions of it, where a tool of radius `r` can
    /// reach the stock in X and Y.
    fn over_stock(&self, p0: [f64; 3], p1: [f64; 3], r: f64) -> Option<(f64, f64)> {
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

    /// Sweeps `tool` (tip at the points) from `p0` to `p1` and removes what it passes through. A
    /// tap removes nothing: it cuts only the thread, which is not modelled (#54).
    pub fn sweep(&mut self, tool: &Tool, p0: [f64; 3], p1: [f64; 3], line: u32) -> Cut {
        if matches!(tool.shape, crate::tools::Shape::Tap(_)) {
            return Cut::default();
        }
        self.pass(tool, p0, p1, line, true)
    }

    /// What [`Dexel::sweep`] would remove, with the stock left as it is.
    pub fn probe(&mut self, tool: &Tool, p0: [f64; 3], p1: [f64; 3]) -> Cut {
        self.pass(tool, p0, p1, 0, false)
    }

    /// The top of the material at (x, y), or `None` outside the stock.
    pub fn top_at(&self, x: f64, y: f64) -> Option<f64> {
        let i = ((x - self.x0) / self.cell).floor();
        let j = ((y - self.y0) / self.cell).floor();
        let inside = i >= 0.0 && j >= 0.0 && (i as usize) < self.nx && (j as usize) < self.ny;
        inside.then(|| self.h[j as usize * self.nx + i as usize])
    }

    /// Whether a disc of radius `r` moved in X and Y from `p0` to `p1` reaches the stock while
    /// no column centre lies under it: the grid then cannot tell what the disc passes over.
    pub fn too_coarse(&self, p0: [f64; 3], p1: [f64; 3], r: f64) -> bool {
        if self.over_stock(p0, p1, r).is_none() {
            return false;
        }
        let lo = |k: usize| p0[k].min(p1[k]) - r;
        let hi = |k: usize| p0[k].max(p1[k]) + r;
        let (Some((i0, i1)), Some((j0, j1))) =
            (self.span(lo(0), hi(0), 0), self.span(lo(1), hi(1), 1))
        else {
            return true;
        };
        let (ux, uy) = (p1[0] - p0[0], p1[1] - p0[1]);
        let uu = ux * ux + uy * uy;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (x, y) = self.centre(i, j);
                let s = if uu > 0.0 {
                    (((x - p0[0]) * ux + (y - p0[1]) * uy) / uu).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if (x - p0[0] - s * ux).hypot(y - p0[1] - s * uy) <= r {
                    return false;
                }
            }
        }
        true
    }

    fn pass(&mut self, tool: &Tool, p0: [f64; 3], p1: [f64; 3], line: u32, remove: bool) -> Cut {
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
        let first = ((s0 * n as f64).floor() as usize).saturating_sub(1);
        let last = ((s1 * n as f64).ceil() as usize).saturating_add(1).min(n);
        for c in first..last {
            let (sa, sb) = (c as f64 / n as f64, (c + 1) as f64 / n as f64);
            let (q0, q1) = (at(sa), at(sb));
            if q0[2].min(q1[2]) >= self.top {
                continue;
            }
            let Some((i0, i1)) = self.span(q0[0].min(q1[0]) - r, q0[0].max(q1[0]) + r, 0) else {
                continue;
            };
            let Some((j0, j1)) = self.span(q0[1].min(q1[1]) - r, q0[1].max(q1[1]) + r, 1) else {
                continue;
            };
            // No point of the tool gets below its tip, so a column that is already this low cannot
            // be cut: most columns under the tool in a pocket, and the test is much cheaper.
            let floor = q0[2].min(q1[2]).max(self.bottom);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let k = j * self.nx + i;
                    let old = self.h[k];
                    if old <= floor {
                        continue;
                    }
                    let (x, y) = self.centre(i, j);
                    let Some(f) = lowest(tool, q0, q1, x, y) else {
                        continue;
                    };
                    let new = f.max(self.bottom);
                    if new < old - 1e-9 {
                        if remove {
                            self.h[k] = new;
                            self.line[k] = line;
                        }
                        cut.volume += (old - new) * self.cell * self.cell;
                        if old - new > cut.depth {
                            cut.depth = old - new;
                            cut.at = [x, y, new];
                        }
                    }
                }
            }
        }
        cut
    }
}

/// The lowest point of the tool's lower envelope over the column (x, y) while the tip moves from
/// `q0` to `q1`, or `None` when the tool does not pass over the column.
pub fn lowest(tool: &Tool, q0: [f64; 3], q1: [f64; 3], x: f64, y: f64) -> Option<f64> {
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
    if matches!(tool.shape, crate::tools::Shape::Flat) {
        return Some(g(lo).min(g(hi)));
    }
    if dz.abs() < 1e-12 {
        return Some(g((wu / uu).clamp(lo, hi)));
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
