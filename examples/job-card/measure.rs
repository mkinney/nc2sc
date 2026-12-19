//! Measures the machined part on the dexel grid: the part without its offcuts, its outline, the
//! flat floors and the openings that go through. Provenance: our own code (flood fill on a height
//! grid).

use gcode_sim::dexel::Dexel;

/// Heights closer than this (mm) are one level.
const LEVEL_MM: f64 = 0.01;
/// Regions smaller than this (mm2) are not listed.
const MIN_AREA_MM2: f64 = 4.0;
/// Nor are regions with no square of 2 N + 1 cells in them: they are the steps of a slope.
const MIN_HALF_WIDTH: usize = 3;

/// One connected flat area, seen from above.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    /// Height (mm); the stock bottom for an opening that goes through.
    pub z: f64,
    pub through: bool,
    pub area: f64,
    pub min: [f64; 2],
    pub max: [f64; 2],
    /// The diameter, when the region is a full round.
    pub round: Option<f64>,
    /// It reaches the edge of the grid, so it may go on outside it.
    pub at_edge: bool,
    /// The program cut it (the uncut stock top is a region too).
    pub cut: bool,
}

impl Region {
    pub fn centre(&self) -> [f64; 2] {
        [0, 1].map(|k| (self.min[k] + self.max[k]) / 2.0)
    }

    pub fn size(&self) -> [f64; 2] {
        [0, 1].map(|k| self.max[k] - self.min[k])
    }
}

/// Cells of one group and its box in cell indexes.
struct Group {
    cells: Vec<usize>,
    lo: [usize; 2],
    hi: [usize; 2],
}

/// Groups the cells that touch by a side and have the same key; `None` is in no group.
fn groups(d: &Dexel, key: impl Fn(usize) -> Option<i64>) -> Vec<Group> {
    let mut seen = vec![false; d.h.len()];
    let mut out = Vec::new();
    for start in 0..d.h.len() {
        let Some(k) = key(start).filter(|_| !seen[start]) else {
            continue;
        };
        let mut g = Group {
            cells: Vec::new(),
            lo: [usize::MAX; 2],
            hi: [0; 2],
        };
        let mut todo = vec![start];
        seen[start] = true;
        while let Some(c) = todo.pop() {
            let (i, j) = (c % d.nx, c / d.nx);
            g.cells.push(c);
            g.lo = [g.lo[0].min(i), g.lo[1].min(j)];
            g.hi = [g.hi[0].max(i), g.hi[1].max(j)];
            let next = [
                (i > 0).then(|| c - 1),
                (i + 1 < d.nx).then(|| c + 1),
                (j > 0).then(|| c - d.nx),
                (j + 1 < d.ny).then(|| c + d.nx),
            ];
            for n in next.into_iter().flatten() {
                if !seen[n] && key(n) == Some(k) {
                    seen[n] = true;
                    todo.push(n);
                }
            }
        }
        out.push(g);
    }
    out
}

fn solid(d: &Dexel, c: usize) -> bool {
    d.h[c] > d.bottom + 1e-6
}

/// Keeps the largest connected piece and removes the others (the offcuts that fall away when the
/// program cuts the outline through). Gives the number of pieces removed.
pub fn drop_offcuts(d: &mut Dexel) -> usize {
    let mut pieces = groups(d, |c| solid(d, c).then_some(0));
    pieces.sort_by_key(|g| std::cmp::Reverse(g.cells.len()));
    for g in pieces.iter().skip(1) {
        for &c in &g.cells {
            d.h[c] = d.bottom;
        }
    }
    pieces.len().saturating_sub(1)
}

/// One cell of the group has only cells of its own level around it.
fn is_wide(d: &Dexel, g: &Group, level: impl Fn(usize) -> Option<i64>) -> bool {
    const N: usize = MIN_HALF_WIDTH;
    g.cells.iter().any(|&c| {
        let (i, j) = (c % d.nx, c / d.nx);
        let inside = i >= N && j >= N && i + N < d.nx && j + N < d.ny;
        inside && (j - N..=j + N).all(|b| (i - N..=i + N).all(|a| level(b * d.nx + a) == level(c)))
    })
}

/// The flat regions, highest first and then the largest first.
pub fn regions(d: &Dexel) -> Vec<Region> {
    let a = d.cell * d.cell;
    let level = |c: usize| {
        Some(if solid(d, c) {
            (d.h[c] / LEVEL_MM).round() as i64
        } else {
            i64::MIN
        })
    };
    let mut out: Vec<Region> = groups(d, level)
        .iter()
        .filter(|g| g.cells.len() as f64 * a >= MIN_AREA_MM2 && is_wide(d, g, level))
        .map(|g| {
            let area = g.cells.len() as f64 * a;
            let min = [
                d.x0 + g.lo[0] as f64 * d.cell,
                d.y0 + g.lo[1] as f64 * d.cell,
            ];
            let max = [
                d.x0 + (g.hi[0] + 1) as f64 * d.cell,
                d.y0 + (g.hi[1] + 1) as f64 * d.cell,
            ];
            let first = g.cells[0];
            Region {
                z: d.h[first],
                through: !solid(d, first),
                area,
                min,
                max,
                round: round(area, max[0] - min[0], max[1] - min[1], d.cell),
                at_edge: g.lo.contains(&0) || g.hi[0] + 1 == d.nx || g.hi[1] + 1 == d.ny,
                cut: g.cells.iter().any(|&c| d.line[c] != 0),
            }
        })
        .collect();
    out.sort_by(|p, q| q.z.total_cmp(&p.z).then(q.area.total_cmp(&p.area)));
    out
}

/// The diameter from the area, when the box is square and the area is that of a circle in it.
fn round(area: f64, w: f64, h: f64, cell: f64) -> Option<f64> {
    let disc = std::f64::consts::FRAC_PI_4 * w * h;
    let square = (w - h).abs() <= 2.5 * cell;
    let full = (area - disc).abs() <= disc * 0.02 + 2.0 * cell * w;
    (square && full).then(|| 2.0 * (area / std::f64::consts::PI).sqrt())
}

/// The box of the part in X and Y, and whether the program cut all of its outline (no side of the
/// part is a side of the stock).
pub fn outline(d: &Dexel) -> Option<([f64; 2], [f64; 2], bool)> {
    let (mut lo, mut hi) = ([usize::MAX; 2], [0usize; 2]);
    for c in (0..d.h.len()).filter(|&c| solid(d, c)) {
        let (i, j) = (c % d.nx, c / d.nx);
        lo = [lo[0].min(i), lo[1].min(j)];
        hi = [hi[0].max(i), hi[1].max(j)];
    }
    if lo[0] == usize::MAX {
        return None;
    }
    let free = lo[0] > 0 && lo[1] > 0 && hi[0] + 1 < d.nx && hi[1] + 1 < d.ny;
    Some((
        [d.x0 + lo[0] as f64 * d.cell, d.y0 + lo[1] as f64 * d.cell],
        [
            d.x0 + (hi[0] + 1) as f64 * d.cell,
            d.y0 + (hi[1] + 1) as f64 * d.cell,
        ],
        free,
    ))
}

/// Volume of the material on the grid (mm3).
pub fn volume(d: &Dexel) -> f64 {
    d.h.iter().map(|h| h - d.bottom).sum::<f64>() * d.cell * d.cell
}
