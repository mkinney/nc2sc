//! Compares the rebuilt features with the simulated stock, column by column, and names the tools
//! and the program lines of what the features leave out. Provenance: our own check.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Floor;
use super::holes::Hole;
use super::outline::polygon;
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
}

/// The first cell whose centre is at or past `v` along one axis (from `origin`, `n` cells). The
/// cells before it are the ones that a cut ending at `v` takes: the features are cut to this rule,
/// so the check counts the stock to it as well.
fn first_at(origin: f64, cell: f64, n: usize, v: f64) -> usize {
    ((v - origin) / cell - 0.5).ceil().clamp(0.0, n as f64) as usize
}

/// An error unless `cfg` gives the grid of the simulation: the check compares them cell by cell.
pub fn same_grid(sim: &Dexel, cfg: &Config) -> Result<(), String> {
    if cfg.resolution == sim.cell {
        return Ok(());
    }
    Err(format!(
        "the rebuild resolution {} mm is not the simulation resolution {} mm: run both with the same --res",
        cfg.resolution, sim.cell
    ))
}

/// Lowers the columns inside the rings of a floor to its depth (even-odd along each row).
fn cut(d: &mut Dexel, f: &Floor) {
    let rings: Vec<_> = std::iter::once(&f.outline)
        .chain(&f.islands)
        .map(|r| polygon(r, d.cell))
        .collect();
    let z = f.z.max(d.bottom);
    let mut xs = vec![Vec::new(); d.ny];
    for ring in &rings {
        for (n, a) in ring.iter().enumerate() {
            let b = ring[(n + 1) % ring.len()];
            let (lo, hi) = if a[1] <= b[1] { (*a, b) } else { (b, *a) };
            let row = |y: f64| first_at(d.y0, d.cell, d.ny, y);
            for (j, row) in xs.iter_mut().enumerate().take(row(hi[1])).skip(row(lo[1])) {
                let y = d.y0 + (j as f64 + 0.5) * d.cell;
                row.push(lo[0] + (hi[0] - lo[0]) * (y - lo[1]) / (hi[1] - lo[1]));
            }
        }
    }
    for (j, row) in xs.iter_mut().enumerate() {
        row.sort_by(f64::total_cmp);
        for pair in row.as_chunks::<2>().0 {
            let col = |x: f64| first_at(d.x0, d.cell, d.nx, x);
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
    let mut d = Dexel::new(&out.report.stock_mm, cfg.resolution)?;
    if (d.nx, d.ny, d.x0, d.y0) != (sim.nx, sim.ny, sim.x0, sim.y0) {
        return Err("the report stock is not the grid of the simulation".into());
    }
    for f in floors {
        cut(&mut d, f);
    }
    for h in holes {
        for (k, z) in h.columns(&d) {
            d.h[k] = d.h[k].min(z);
        }
    }
    // When the cell does not divide the stock, the centre of the last column can lie outside it,
    // or on its side. The cut of the features stops before that column: so does the check.
    let max = out.report.stock_mm.max;
    let (nx, ny) = (d.nx, d.ny);
    let (last_i, last_j) = (
        first_at(d.x0, d.cell, nx, max[0]),
        first_at(d.y0, d.cell, ny, max[1]),
    );
    // With no column to compare, every program would match.
    if last_i == 0 || last_j == 0 {
        return Err(format!(
            "no cell centre is inside the stock at the resolution {} mm, so the rebuilt model cannot be checked: use a finer --res",
            d.cell
        ));
    }
    let in_stock = |i: usize, j: usize| i < last_i && j < last_j;
    let removed = |d: &Dexel| {
        let columns = (0..nx * ny).filter(|k| in_stock(k % nx, k / nx));
        columns.map(|k| d.top - d.h[k]).sum::<f64>() * d.cell * d.cell
    };
    let mut c = Check {
        simulated_mm3: removed(sim),
        rebuilt_mm3: removed(&d),
        ..Check::default()
    };
    let mut lines: BTreeMap<u32, usize> = BTreeMap::new();
    for j in 0..ny {
        for i in 0..nx {
            let k = j * d.nx + i;
            let off = d.h[k] - sim.h[k];
            if off.abs() <= cfg.tolerance || !in_stock(i, j) {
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
    Ok(c)
}

/// One text for each tool that cut the columns that are off, from the columns of each line.
fn by_tool(out: &Outcome, cfg: &Config, lines: &BTreeMap<u32, usize>) -> Vec<String> {
    let prog = &out.program;
    let mut tools: BTreeMap<String, (u32, u32, usize)> = BTreeMap::new();
    let names: BTreeMap<u32, String> = prog
        .moves
        .iter()
        .filter(|m| lines.contains_key(&(m.line as u32)))
        .filter_map(|m| {
            let t = prog.tool_of(m, &cfg.tools)?;
            let name = format!("T{} {:?} D{:.3}", t.number, t.shape, t.diameter);
            Some((m.line as u32, name))
        })
        .collect();
    for (line, n) in lines {
        let name = names.get(line).cloned().unwrap_or("uncut stock".into());
        let e = tools.entry(name).or_insert((*line, *line, 0));
        *e = (e.0.min(*line), e.1.max(*line), e.2 + n);
    }
    let cell = cfg.resolution * cfg.resolution;
    tools
        .into_iter()
        .map(|(name, (a, b, n))| {
            format!(
                "{name}, lines {a} to {b}: {:.2} mm2 of its cut",
                n as f64 * cell
            )
        })
        .collect()
}
