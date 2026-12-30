//! Deviation of the simulated part from the model: for each dexel column, the signed distance
//! from the top of its material to the model surface (negative: over-cut, the point is inside the
//! model; positive: material left), the worst values, and pass or fail at a tolerance.
//! Model material gone above that top counts too, so a gouge is found when its floor is near
//! another model surface. Walls are found to within half a cell. Provenance: our own method.

use std::collections::BTreeMap;

use crate::catalog::t;
use serde::Serialize;

use crate::dexel::Dexel;
use crate::grid::Grid;
use crate::model::Model;

/// A rectangle in X and Y (mm) that the caller gives to another setup: stock that this program
/// never cuts there does not fail the comparison. An over-cut in it still does.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Region {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl Region {
    /// A region from its corners; both sides must be above 0.
    pub fn new(min: [f64; 2], max: [f64; 2]) -> Result<Region, String> {
        if min[0] < max[0] && min[1] < max[1] {
            Ok(Region { min, max })
        } else {
            Err(t("deviation.region_needs_xmin_xmax").into())
        }
    }

    fn holds(&self, x: f64, y: f64) -> bool {
        (self.min[0]..=self.max[0]).contains(&x) && (self.min[1]..=self.max[1]).contains(&y)
    }
}

/// One worst point.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Worst {
    /// mm; over-cut and under-cut are both written as positive amounts.
    pub amount_mm: f64,
    pub at_mm: [f64; 3],
    /// The program line that last cut this column (0: never cut).
    pub line: u32,
    /// The program of `line`, when it is an earlier one on the same bar (#208).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// The true distance is at least `amount_mm` (no model surface within the search radius).
    pub at_least: bool,
}

/// The columns out of tolerance that one program line cut last.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ByLine {
    pub line: u32,
    /// As in [`Worst::program`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    pub columns: usize,
    pub max_mm: f64,
}

/// At most this many lines are listed in each `*_by_line` list (worst first).
pub const BY_LINE_MAX: usize = 20;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Deviation {
    pub tolerance_mm: f64,
    pub resolution_mm: f64,
    pub columns: usize,
    pub max_overcut: Worst,
    /// Material left over the model where the program cut.
    pub max_undercut: Worst,
    /// Material left where the program never cut, the regions of another setup included.
    pub max_stock_left_uncut: Worst,
    pub overcut_columns: usize,
    pub undercut_columns: usize,
    /// Never-cut columns over tolerance outside `other_setup` (a missing operation): they fail.
    pub uncut_columns_over_tol: usize,
    /// Never-cut columns over tolerance inside `other_setup`: ignored at the caller's word.
    pub uncut_columns_excluded: usize,
    /// The regions that the caller gave to another setup.
    pub other_setup: Vec<Region>,
    /// The lines that over-cut, worst first.
    pub overcut_by_line: Vec<ByLine>,
    /// The lines that last cut a column where material is left, worst first.
    pub undercut_by_line: Vec<ByLine>,
    pub pass: bool,
    /// The signed deviation of each column (mm), row-major as the dexel; NaN where both the part
    /// and the model are empty.
    #[serde(skip)]
    pub field: Vec<f32>,
}

/// What is compared of a column. All of it, but for a bar that is cut from several sides (#13).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Column {
    Whole,
    /// Only the model material that is gone: its top is a face that is judged from another side.
    GoneOnly,
    Skip,
}

/// Compares `dex` with `model` at `tol` (mm). Another setup removes the uncut stock of the
/// regions in `other_setup`. A model too far from zero is an error.
pub fn compare(
    dex: &Dexel,
    model: &Model,
    tol: f64,
    other_setup: &[Region],
) -> Result<Deviation, String> {
    compare_columns(dex, model, tol, other_setup, |_| Column::Whole)
}

/// [`compare`], with what `how` says of each column.
pub(crate) fn compare_columns(
    dex: &Dexel,
    model: &Model,
    tol: f64,
    other_setup: &[Region],
    how: impl Fn(usize) -> Column,
) -> Result<Deviation, String> {
    let grid = Grid::new(model, (dex.cell * 4.0).max(0.5))?;
    let cap = (20.0 * tol).max(10.0 * dex.cell).max(1.0);
    let mut dev = Deviation {
        tolerance_mm: tol,
        resolution_mm: dex.cell,
        other_setup: other_setup.to_vec(),
        field: vec![f32::NAN; dex.h.len()],
        ..Deviation::default()
    };
    let mut over: BTreeMap<u32, ByLine> = BTreeMap::new();
    let mut under: BTreeMap<u32, ByLine> = BTreeMap::new();
    for j in 0..dex.ny {
        for i in 0..dex.nx {
            let k = j * dex.nx + i;
            let how = how(k);
            if how == Column::Skip {
                continue;
            }
            let (x, y) = dex.centre(i, j);
            let zs = grid.crossings(x, y);
            let h = dex.h[k];
            let gone = removed(&grid, &zs, [x, y, h], cap);
            let top = (how == Column::Whole && h > dex.bottom + 1e-9).then(|| {
                let above = zs.iter().filter(|&&z| z > h).count();
                (surface(&grid, &zs, [x, y, h], cap), above % 2 == 1)
            });
            // The top of the column, unless the model material gone above it is the worse error.
            let (point, inside) = match (top, gone) {
                (Some((t, true)), Some(g)) if g.d > t.d => (g, true),
                (Some((_, false)), Some(g)) if g.d > tol => (g, true),
                (Some((t, inside)), _) => (t, inside),
                (None, Some(g)) => (g, true),
                (None, None) => continue,
            };
            let Probe { p, d, at_least } = point;
            dev.columns += 1;
            let signed = if inside { -d } else { d };
            dev.field[k] = signed as f32;
            let line = dex.line[k];
            let worst = Worst {
                amount_mm: d,
                at_mm: p,
                line,
                program: None,
                at_least,
            };
            if d > tol && line != 0 {
                let e = if inside { &mut over } else { &mut under };
                let b = e.entry(line).or_insert(ByLine {
                    line,
                    ..ByLine::default()
                });
                b.columns += 1;
                b.max_mm = b.max_mm.max(d);
            }
            if inside {
                if d > tol {
                    dev.overcut_columns += 1;
                }
                if d > dev.max_overcut.amount_mm {
                    dev.max_overcut = worst;
                }
            } else if line != 0 {
                if d > tol {
                    dev.undercut_columns += 1;
                }
                if d > dev.max_undercut.amount_mm {
                    dev.max_undercut = worst;
                }
            } else {
                if d > tol {
                    if other_setup.iter().any(|r| r.holds(x, y)) {
                        dev.uncut_columns_excluded += 1;
                    } else {
                        dev.uncut_columns_over_tol += 1;
                    }
                }
                if d > dev.max_stock_left_uncut.amount_mm {
                    dev.max_stock_left_uncut = worst;
                }
            }
        }
    }
    dev.overcut_by_line = worst_lines(over);
    dev.undercut_by_line = worst_lines(under);
    dev.pass =
        dev.overcut_columns == 0 && dev.undercut_columns == 0 && dev.uncut_columns_over_tol == 0;
    Ok(dev)
}

/// A point and its distance to the model surface.
struct Probe {
    p: [f64; 3],
    d: f64,
    at_least: bool,
}

/// The distance from `p` to the nearest model surface; `zs` are the surfaces on its vertical.
fn surface(grid: &Grid, zs: &[f64], p: [f64; 3], cap: f64) -> Probe {
    let dv = zs
        .iter()
        .map(|z| (z - p[2]).abs())
        .fold(f64::INFINITY, f64::min);
    let (d, at_least) = match grid.nearest(p, dv.min(cap)) {
        Some(d) => (d.min(dv), false),
        None if dv.is_finite() => (dv, dv > cap),
        None => (cap, true),
    };
    Probe { p, d, at_least }
}

/// The model material gone above the column top `[x, y, h]`: the worst of its vertical pieces,
/// each measured at its middle. Beside a correct wall that point is still within half a cell of
/// the wall. A whole layer of the model that is gone counts with its thickness, because its middle
/// is only half of that from the surface.
fn removed(grid: &Grid, zs: &[f64], [x, y, h]: [f64; 3], cap: f64) -> Option<Probe> {
    let mut worst: Option<Probe> = None;
    // Pairs from the highest surface down: the model is solid between the two of a pair.
    let down: Vec<f64> = zs.iter().rev().copied().collect();
    for pair in down.as_chunks::<2>().0 {
        let (hi, lo) = (pair[0], pair[1].max(h));
        let len = hi - lo;
        if len < 1e-9 {
            continue;
        }
        let mut q = surface(grid, zs, [x, y, 0.5 * (hi + lo)], cap);
        let whole = pair[1] >= h - 1e-9;
        if whole && !q.at_least && q.d >= 0.5 * len * (1.0 - 1e-6) {
            q.d = len;
        }
        if worst.as_ref().is_none_or(|w| q.d > w.d) {
            worst = Some(q);
        }
    }
    worst
}

pub(crate) fn worst_lines(m: BTreeMap<u32, ByLine>) -> Vec<ByLine> {
    let mut v: Vec<ByLine> = m.into_values().collect();
    v.sort_by(|a, b| b.max_mm.total_cmp(&a.max_mm).then(a.line.cmp(&b.line)));
    v.truncate(BY_LINE_MAX);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dexel::Stock;

    fn plate_model() -> Model {
        // A 20 x 20 x 10 block; the same as the stock below.
        let (min, max) = ([0.0, 0.0, -10.0], [20.0, 20.0, 0.0]);
        let c = |i: usize| {
            [
                if i & 1 == 0 { min[0] } else { max[0] },
                if i & 2 == 0 { min[1] } else { max[1] },
                if i & 4 == 0 { min[2] } else { max[2] },
            ]
        };
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let mut tris = Vec::new();
        for q in quads {
            tris.push([c(q[0]), c(q[1]), c(q[2])]);
            tris.push([c(q[0]), c(q[2]), c(q[3])]);
        }
        Model::new(tris).unwrap()
    }

    #[test]
    fn untouched_stock_equal_to_model_passes() {
        let stock = Stock {
            min: [0.0, 0.0, -10.0],
            max: [20.0, 20.0, 0.0],
        };
        let dex = Dexel::new(&stock, 0.5).unwrap();
        let d = compare(&dex, &plate_model(), 0.05, &[]).unwrap();
        assert!(d.pass);
        assert!(d.max_overcut.amount_mm < 1e-9);
        assert!(d.max_stock_left_uncut.amount_mm < 1e-9);
    }

    #[test]
    fn a_dip_is_an_overcut() {
        let stock = Stock {
            min: [0.0, 0.0, -10.0],
            max: [20.0, 20.0, 0.0],
        };
        let mut dex = Dexel::new(&stock, 0.5).unwrap();
        dex.h[10 * dex.nx + 10] = -0.4;
        dex.line[10 * dex.nx + 10] = 7;
        let d = compare(&dex, &plate_model(), 0.05, &[]).unwrap();
        assert!(!d.pass);
        assert!((d.max_overcut.amount_mm - 0.4).abs() < 1e-9);
        assert_eq!(d.max_overcut.line, 7);
    }
}
