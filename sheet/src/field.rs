//! The kerf on a grid of points over the sheet: for each point near a cut, the distance to the
//! edge of the kerf (below zero in the kerf) and the first step of a cut that takes it away. Points
//! are kept in tiles of 64 by 64, only where a cut passes, so a large sheet with a thin kerf stays small.
//! Provenance: distance to a line segment and union-find, both elementary; our own code.

use std::collections::HashMap;

use crate::cuts::Cut;
use crate::geom::{P, seg_dist};
use crate::wire::marks::Marks;
use gcode_sim::catalog::{f3, t, tr};

/// The sheet (mm): its lower left and upper right corners.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Sheet {
    pub min: P,
    pub max: P,
}

/// Points along one side of a tile.
pub const T: usize = 64;
const TT: usize = T * T;
/// Most tiles with points, about 70 kB each with the region search.
const MAX_TILES: usize = 8_000;
/// Most tiles of the sheet, kept or not.
const MAX_SHEET_TILES: usize = 16_000_000;
/// No cut takes the point away.
pub const NEVER: u32 = u32::MAX;

/// A grid point; one step outside of the sheet is allowed, and is never material.
pub type Node = (i64, i64);

#[derive(Clone)]
pub struct Field {
    pub sheet: Sheet,
    /// The last point in X and in Y.
    pub last: [usize; 2],
    /// The steps between points (mm), whole numbers of them on each side of the sheet.
    pub step: P,
    /// Tiles in X and in Y.
    pub tiles: [usize; 2],
    pub kept: HashMap<u32, usize>,
    pub edge: Vec<f32>,
    /// The first step that takes the point away. A step is a short piece of a cut's path; they are
    /// numbered through the program.
    pub first: Vec<u32>,
    /// The cut of each step.
    pub steps: Vec<u32>,
    /// A kerf is this much wider on each side (mm), so that a point on its edge is cut by the first
    /// of two cuts there, whatever the rounding is. Only a wire EDM program sets it.
    pub room: f64,
    /// What was loose at a stop; only a wire EDM program sets it.
    pub marks: Marks,
}

/// The number of steps from `a` to `b`.
fn parts(a: P, b: P, longest: f64) -> usize {
    (crate::geom::dist(a, b) / longest).ceil().max(1.0) as usize
}

impl Field {
    pub fn new(sheet: Sheet, cell: f64) -> Result<Field, String> {
        let size = [0, 1].map(|k| sheet.max[k] - sheet.min[k]);
        if !size.iter().all(|s| s.is_finite() && *s > 0.0) {
            return Err(t("sheet.field.sheet_no_size").into());
        }
        let last = size.map(|s| (s / cell).ceil().max(1.0));
        let tiles = last.map(|n| ((n + 1.0) / T as f64).ceil());
        if tiles[0] * tiles[1] > MAX_SHEET_TILES as f64 {
            return Err(tr!(
                "sheet.field.sheet_resolution_too_large",
                x = format_args!("{:.0}", size[0]),
                y = format_args!("{:.0}", size[1]),
                cell = f3(cell)
            ));
        }
        Ok(Field {
            sheet,
            last: last.map(|n| n as usize),
            step: [size[0] / last[0], size[1] / last[1]],
            tiles: tiles.map(|n| n as usize),
            kept: HashMap::new(),
            edge: Vec::new(),
            first: Vec::new(),
            steps: Vec::new(),
            room: 0.0,
            marks: Marks::default(),
        })
    }

    pub fn cell(&self) -> f64 {
        self.step[0].max(self.step[1])
    }

    pub fn point(&self, n: Node) -> P {
        [
            self.sheet.min[0] + n.0 as f64 * self.step[0],
            self.sheet.min[1] + n.1 as f64 * self.step[1],
        ]
    }

    /// The grid point nearest to `p`.
    pub fn nearest(&self, p: P) -> Node {
        let at = |k: usize| ((p[k] - self.sheet.min[k]) / self.step[k]).round() as i64;
        (at(0), at(1))
    }

    pub fn on_sheet(&self, n: Node) -> bool {
        n.0 >= 0 && n.1 >= 0 && n.0 as usize <= self.last[0] && n.1 as usize <= self.last[1]
    }

    /// The number of the tile of a point on the sheet, and the place of the point in it.
    pub fn place(&self, n: Node) -> (u32, usize) {
        let (i, j) = (n.0 as usize, n.1 as usize);
        let t = (j / T) * self.tiles[0] + i / T;
        (t as u32, (j % T) * T + i % T)
    }

    /// The index in [`Field::edge`] of a point on the sheet, when its tile is kept.
    pub fn index(&self, n: Node) -> Option<usize> {
        let (t, k) = self.place(n);
        self.kept.get(&t).map(|s| s * TT + k)
    }

    /// The distance to the kerf's edge; far away when no cut passes near.
    pub fn value(&self, n: Node) -> f64 {
        self.index(n)
            .map_or(f64::from(f32::MAX), |i| f64::from(self.edge[i]))
    }

    pub fn material(&self, n: Node) -> bool {
        self.on_sheet(n) && self.value(n) > 0.0
    }

    /// Takes the kerf of cut number `k` away. The cuts come in the order of the program.
    pub fn cut(&mut self, k: u32, cut: &Cut) -> Result<(), String> {
        self.path(k, cut.kerf, &cut.pts)
    }

    /// Takes the kerf along `pts` away, as the next steps of cut number `k`.
    pub fn path(&mut self, k: u32, kerf: f64, pts: &[P]) -> Result<(), String> {
        let half = kerf / 2.0;
        // The points beside the kerf need their distance too: the edge is found between points.
        let reach = half + 2.5 * self.cell();
        // Half a kerf: what a cut takes from a part after it let it go is counted by whole steps.
        let longest = half.max(self.cell());
        for w in pts.windows(2) {
            let n = parts(w[0], w[1], longest);
            let at = |i: usize| {
                let f = i as f64 / n as f64;
                [0, 1].map(|c| w[0][c] + (w[1][c] - w[0][c]) * f)
            };
            for i in 0..n {
                let step = self.steps.len() as u32;
                self.steps.push(k);
                self.piece(step, at(i), at(i + 1), half, reach)?;
            }
        }
        Ok(())
    }

    /// The length of each step of the cut (mm).
    pub fn lengths(&self, cut: &Cut) -> Vec<f64> {
        let longest = (cut.kerf / 2.0).max(self.cell());
        let of = |w: &[P]| {
            let n = parts(w[0], w[1], longest);
            std::iter::repeat_n(crate::geom::dist(w[0], w[1]) / n as f64, n)
        };
        cut.pts.windows(2).flat_map(of).collect()
    }

    fn piece(&mut self, step: u32, a: P, b: P, half: f64, reach: f64) -> Result<(), String> {
        let lim = |c: usize| {
            let (lo, hi) = (a[c].min(b[c]) - reach, a[c].max(b[c]) + reach);
            let at = |v: f64| (v - self.sheet.min[c]) / self.step[c];
            (
                at(lo).ceil().max(0.0) as i64,
                at(hi).floor().min(self.last[c] as f64) as i64,
            )
        };
        let ((i0, i1), (j0, j1)) = (lim(0), lim(1));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let d = seg_dist(self.point((i, j)), a, b);
                if d > reach {
                    continue;
                }
                let at = self.keep((i, j))?;
                // A slug that was taken out at a stop is not there to be cut.
                if self.marks.out(at) {
                    continue;
                }
                let e = (d - half - self.room) as f32;
                self.edge[at] = self.edge[at].min(e);
                if e <= 0.0 && self.first[at] == NEVER {
                    self.first[at] = step;
                }
            }
        }
        Ok(())
    }

    fn keep(&mut self, n: Node) -> Result<usize, String> {
        let (t, k) = self.place(n);
        let slots = self.kept.len();
        let slot = match self.kept.get(&t) {
            Some(s) => *s,
            None if slots >= MAX_TILES => {
                return Err(tr!(
                    "sheet.field.cuts_need_more_points",
                    cell = f3(self.cell())
                ));
            }
            None => {
                self.kept.insert(t, slots);
                self.edge.resize((slots + 1) * TT, f32::MAX);
                self.first.resize((slots + 1) * TT, NEVER);
                self.marks.split(t, slots);
                slots
            }
        };
        Ok(slot * TT + k)
    }
}
