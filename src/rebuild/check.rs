//! Compares the rebuilt features with the simulated stock, column by column, and names the tools
//! and the program lines of what the features leave out. Provenance: our own check.

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::{f2, names, t, tr};
use serde::Serialize;

use super::Floor;
use super::holes::Hole;
use super::outline::polygon;
use super::sides::not_compared;
use crate::dexel::Dexel;
use crate::{Config, Outcome};

/// The features against the simulation.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Check {
    /// Columns whose rebuilt top is at no height that the simulation has in the nine cells there,
    /// or that the simulation cuts lower than the rebuilt model does in all of these nine cells.
    pub columns_off: usize,
    /// The worst of them: rebuilt top less simulated top (mm), and where.
    pub worst_mm: f64,
    pub worst_at: [f64; 2],
    pub simulated_mm3: f64,
    pub rebuilt_mm3: f64,
    /// Each tool with columns that are off: its lines and the area.
    pub not_rebuilt: Vec<String>,
    /// Cuts at a side of the stock that the features do not have and the columns do not show (#94).
    pub not_compared: Vec<String>,
}

/// A stock side this near one cell (in cells) is a full cell: the rounding of `max - min`.
const FULL_CELL: f64 = 1e-6;

/// An error unless `cfg` gives the grid of the simulation: the check compares them cell by cell.
pub fn same_grid(sim: &Dexel, cfg: &Config) -> Result<(), String> {
    if cfg.resolution == sim.cell {
        return Ok(());
    }
    Err(tr!(
        "rebuild.check.rebuild_resolution_not_simulation",
        resolution = cfg.resolution,
        cell = sim.cell
    ))
}

/// Lowers the columns inside the rings of a floor to its depth (even-odd along each row).
pub(super) fn cut(d: &mut Dexel, f: &Floor) {
    let rings: Vec<_> = std::iter::once(&f.outline)
        .chain(&f.islands)
        .map(|r| polygon(r, d.cell))
        .collect();
    let z = f.z.max(d.bottom);
    // Only the rows of the outline: a small floor costs little in a large grid (#96).
    let row = |y: f64| d.first_at(y, 1);
    let ys = || rings.iter().flatten().map(|p| p[1]);
    let first = row(ys().fold(f64::MAX, f64::min));
    let last = row(ys().fold(f64::MIN, f64::max)).max(first);
    let mut xs = vec![Vec::new(); last - first];
    for ring in &rings {
        for (n, a) in ring.iter().enumerate() {
            let b = ring[(n + 1) % ring.len()];
            let (lo, hi) = if a[1] <= b[1] { (*a, b) } else { (b, *a) };
            for j in row(lo[1])..row(hi[1]) {
                let y = d.y0 + (j as f64 + 0.5) * d.cell;
                // The rounding margin of `first_at` can put `y` just off the end of the edge.
                let t = ((y - lo[1]) / (hi[1] - lo[1])).clamp(0.0, 1.0);
                xs[j - first].push(lo[0] + (hi[0] - lo[0]) * t);
            }
        }
    }
    for (j, row) in (first..).zip(&mut xs) {
        row.sort_by(f64::total_cmp);
        for pair in row.as_chunks::<2>().0 {
            let col = |x: f64| d.first_at(x, 0);
            for k in j * d.nx + col(pair[0])..j * d.nx + col(pair[1]) {
                d.h[k] = d.h[k].min(z);
            }
        }
    }
}

/// The lowest and the highest top of the nine cells at and round one cell.
fn around(d: &Dexel, i: usize, j: usize) -> [f64; 2] {
    let mut out = [f64::MAX, f64::MIN];
    for b in j.saturating_sub(1)..(j + 2).min(d.ny) {
        for a in i.saturating_sub(1)..(i + 2).min(d.nx) {
            let h = d.h[b * d.nx + a];
            out = [out[0].min(h), out[1].max(h)];
        }
    }
    out
}

/// Cuts the features from a new stock and compares it with the simulated one.
pub fn compare(
    out: &Outcome,
    cfg: &Config,
    floors: &[Floor],
    holes: &[Hole],
) -> Result<Check, String> {
    let sim = &out.dexel;
    same_grid(sim, cfg)?;
    let stock = &out.report.stock_mm;
    let mut d = Dexel::new(stock, cfg.resolution)?;
    if (d.nx, d.ny, d.x0, d.y0, d.inside) != (sim.nx, sim.ny, sim.x0, sim.y0, sim.inside) {
        return Err(t("rebuild.check.report_stock_not_grid").into());
    }
    // The columns that the simulation's own grid has inside the stock.
    let (nx, [last_i, last_j]) = (sim.nx, sim.inside);
    // In a stock narrower than a cell, one column or none stands for all of it: a cut beside its
    // centre would not show, and with no column to compare every program would match.
    let narrow = |a: usize| stock.max[a] - stock.min[a] < d.cell * (1.0 - FULL_CELL);
    if narrow(0) || narrow(1) || last_i == 0 || last_j == 0 {
        return Err(tr!("rebuild.check.stock_less_full_cell", cell = d.cell));
    }
    for f in floors {
        cut(&mut d, f);
    }
    for h in holes {
        for (k, z) in h.columns(&d) {
            d.h[k] = d.h[k].min(z);
        }
    }
    let removed = |d: &Dexel| {
        let columns = (0..last_j).flat_map(|j| j * nx..j * nx + last_i);
        columns.map(|k| d.top - d.h[k]).sum::<f64>() * d.cell * d.cell
    };
    let mut c = Check {
        simulated_mm3: removed(sim),
        rebuilt_mm3: removed(&d),
        ..Check::default()
    };
    let mut lines: BTreeMap<u32, usize> = BTreeMap::new();
    for j in 0..last_j {
        for i in 0..last_i {
            let k = j * nx + i;
            let off = d.h[k] - sim.h[k];
            if off.abs() <= cfg.tolerance {
                continue;
            }
            // A wall is placed to a cell: any height between those of the cells round this one.
            let [lo, hi] = around(sim, i, j);
            // A cut that the features leave out has no such wall: they are higher all round it.
            let left_out = around(&d, i, j)[0] > sim.h[k] + cfg.tolerance;
            if !left_out && d.h[k] >= lo - cfg.tolerance && d.h[k] <= hi + cfg.tolerance {
                continue;
            }
            c.columns_off += 1;
            *lines.entry(sim.line[k]).or_insert(0) += 1;
            if off.abs() > c.worst_mm.abs() {
                c.worst_mm = off;
                c.worst_at = d.centre(i, j).into();
            }
        }
    }
    c.not_rebuilt = by_tool(out, cfg, &lines);
    c.not_compared = not_compared(out, cfg, floors, holes);
    Ok(c)
}

/// One text for each tool that cut the columns that are off, from the columns of each line. More
/// than one tool can run a line of a subprogram (#9): the text then names each of them.
fn by_tool(out: &Outcome, cfg: &Config, lines: &BTreeMap<u32, usize>) -> Vec<String> {
    let prog = &out.program;
    let mut tools: BTreeMap<String, (u32, u32, usize)> = BTreeMap::new();
    let mut names: BTreeMap<u32, BTreeSet<String>> = BTreeMap::new();
    for m in &prog.moves {
        let line = m.line as u32;
        if lines.contains_key(&line)
            && let Some(t) = prog.tool_of(m, &cfg.tools)
        {
            let name = format!("T{} {} D{:.3}", t.number, names::shape(t.shape), t.diameter);
            names.entry(line).or_default().insert(name);
        }
    }
    for (line, n) in lines {
        let name = names
            .get(line)
            .map_or(t("rebuild.check.uncut_stock").into(), |all| {
                let all: Vec<&str> = all.iter().map(String::as_str).collect();
                all.join(t("rebuild.check.or"))
            });
        let e = tools.entry(name).or_insert((*line, *line, 0));
        *e = (e.0.min(*line), e.1.max(*line), e.2 + n);
    }
    let cell = cfg.resolution * cfg.resolution;
    tools
        .into_iter()
        .map(|(name, (a, b, n))| {
            tr!(
                "rebuild.check.lines_mm2_cut",
                name = name,
                from = a,
                to = b,
                area = f2(n as f64 * cell)
            )
        })
        .collect()
}
