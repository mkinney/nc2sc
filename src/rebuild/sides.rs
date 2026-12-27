//! The strip at the +X and the +Y side of a stock that the cell does not divide: the centre of its
//! last, partial cell is outside the stock, so the check has no column there. The stock's side
//! itself (#94) and the partial cell behind it (#155) are looked at instead, in a finer grid, and a
//! cut there that the features leave out is reported.
//! Provenance: our own check.

use std::collections::BTreeSet;

use super::Floor;
use super::check::cut;
use super::holes::Hole;
use crate::catalog::{f2, f3, tr};
use crate::dexel::{Dexel, MAX_CELLS};
use crate::edges::Edges;
use crate::sim::start;
use crate::{Config, Outcome};

/// How far inside the stock's side the look is, in cells: a tool that only touches the side, to
/// the rounding of the program's numbers, cuts nothing there.
const IN: f64 = 0.02;

/// How many columns the strip has for each cell, at least. With one for each cell, a cut narrower
/// than a cell could be between two of them, or between the first one and the corner of the stock.
const PER_CELL: usize = 8;

/// The same for a tool that is narrower than a cell: at least this many columns across it (#155) ...
const PER_TOOL: f64 = 3.0;

/// ... but not more for each cell than this. A strip never has more columns than a grid may have.
const MOST_PER_CELL: usize = 32;

/// How many columns for each cell the narrowest tool of the program needs.
fn per_cell(out: &Outcome, cfg: &Config) -> usize {
    let used = out.program.moves.iter();
    let narrowest = used
        .filter_map(|m| out.program.tool_of(m, &cfg.tools))
        .map(|t| t.diameter)
        .fold(f64::MAX, f64::min);
    let needs = (PER_TOOL * out.dexel.cell / narrowest).ceil();
    // The cast of a float to an integer saturates, and NaN is 0.
    let wanted = (needs as usize).clamp(PER_CELL, MOST_PER_CELL);
    // The strip is at most one and a half cells across. Only a stock of some 400,000 cells along
    // a side gets fewer than `PER_CELL`.
    let longest = out.dexel.nx.max(out.dexel.ny) as f64;
    let fit = (MAX_CELLS as f64 / (1.5 * longest)).sqrt() as usize;
    wanted.min(fit).max(1)
}

/// Columns along a side, `per` for each cell. The last row across has its centres just inside that
/// side, and the first one is a cell behind the partial cell. `axis` is the axis that the side is
/// across; each row starts and ends as near to the two other sides.
fn strip(sim: &Dexel, axis: usize, per: usize, partial: f64) -> Dexel {
    let inset = IN * sim.cell;
    let end = sim.far.map(|f| f - inset);
    let along = 1 - axis;
    let low = [sim.x0, sim.y0];
    let long = end[along] - low[along] - inset;
    let steps = (long / sim.cell * per as f64).ceil().max(1.0);
    // At most `sim.cell / per`, and such that both ends have a column.
    let cell = long / steps;
    let deep = (partial + sim.cell).min(end[axis] - low[axis]);
    let mut count = [0, 0];
    count[along] = steps as usize + 1;
    count[axis] = (deep / cell) as usize + 1;
    // The last centre is at `end`, on both axes.
    let origin = [0, 1].map(|k| end[k] - (count[k] as f64 - 0.5) * cell);
    let n = count[0] * count[1];
    Dexel {
        x0: origin[0],
        y0: origin[1],
        cell,
        nx: count[0],
        ny: count[1],
        inside: count,
        far: sim.far,
        bottom: sim.bottom,
        top: sim.top,
        h: vec![sim.top; n],
        line: vec![0; n],
        // Only the depth that a sweep tells needs these (#119); here only the columns count.
        edges: Edges::default(),
        proper: false,
        work: 0,
        idle: 0,
        below: None,
    }
}

/// The lowest of `h` within `reach` places of each place.
fn lowest_near(h: &[f64], reach: usize) -> Vec<f64> {
    let near = |k: usize| &h[k.saturating_sub(reach)..(k + reach + 1).min(h.len())];
    let low = |k| near(k).iter().copied().fold(f64::MAX, f64::min);
    (0..h.len()).map(low).collect()
}

/// The columns of the partial cell that the program cuts and the features do not, as (place along
/// the side, column). As in the check, the end of a cut is placed to a cell: at the side itself
/// along it, and behind it on both axes.
fn left_out(real: &Dexel, made: &Dexel, axis: usize, per: usize, partial: f64) -> Vec<[usize; 2]> {
    let [across, along] = [[real.nx, real.ny][axis], [real.nx, real.ny][1 - axis]];
    let at = |a: usize, l: usize| {
        if axis == 0 {
            l * real.nx + a
        } else {
            a * real.nx + l
        }
    };
    let near: Vec<Vec<f64>> = (0..across)
        .map(|a| {
            let row: Vec<f64> = (0..along).map(|l| made.h[at(a, l)]).collect();
            lowest_near(&row, per)
        })
        .collect();
    let side = across - 1;
    // The rows in the partial cell.
    let first = side - ((partial / real.cell) as usize).min(side);
    let mut left = Vec::new();
    for l in 0..along {
        let column: Vec<f64> = near.iter().map(|row| row[l]).collect();
        let both = lowest_near(&column, per);
        for a in first..across {
            let model = if a == side { near[a][l] } else { both[a] };
            if real.h[at(a, l)] < model {
                left.push([l, at(a, l)]);
            }
        }
    }
    left
}

/// One text for each side with a cut that neither the features have nor the check compares.
pub fn not_compared(out: &Outcome, cfg: &Config, floors: &[Floor], holes: &[Hole]) -> Vec<String> {
    let sim = &out.dexel;
    let per = per_cell(out, cfg);
    let mut said = Vec::new();
    for (axis, name) in ["+X", "+Y"].into_iter().enumerate() {
        let (count, inside) = ([sim.nx, sim.ny][axis], sim.inside[axis]);
        if inside >= count {
            continue;
        }
        let origin = [sim.x0, sim.y0][axis];
        // From the last centre that is compared, and from the end of its cell, to the side.
        let wide = sim.far[axis] - (origin + (inside as f64 - 0.5) * sim.cell);
        let partial = (wide - 0.5 * sim.cell).max(0.0);
        let mut real = strip(sim, axis, per, partial);
        let mut made = real.clone();
        for m in &out.program.moves {
            if let Some(tool) = out.program.tool_of(m, &cfg.tools) {
                real.sweep(tool, start(m, sim.top), m.to, m.line as u32);
            }
        }
        for f in floors {
            cut(&mut made, f);
        }
        for h in holes {
            for (k, z) in h.columns(&made) {
                made.h[k] = made.h[k].min(z);
            }
        }
        // A cut that is higher than the model by no more than the tolerance is none.
        real.h.iter_mut().for_each(|h| *h += cfg.tolerance);
        let left = left_out(&real, &made, axis, per, partial);
        let lines = left.iter().map(|[_, k]| real.line[*k]);
        let (Some(a), Some(b)) = (lines.clone().min(), lines.max()) else {
            continue;
        };
        // A column stands for the cell round it, the two at the ends for what is inside the stock.
        let places: BTreeSet<usize> = left.iter().map(|[l, _]| *l).collect();
        let last = [made.nx, made.ny][1 - axis] - 1;
        let ends = u8::from(places.contains(&0)) + u8::from(places.contains(&last));
        let long =
            places.len() as f64 * made.cell + f64::from(ends) * (IN * sim.cell - 0.5 * made.cell);
        let deepest = left
            .iter()
            .map(|[_, k]| made.h[*k] - real.h[*k] + cfg.tolerance);
        said.push(tr!(
            "rebuild.sides.cut_not_in_model",
            side = name,
            from = a,
            to = b,
            deep = f3(deepest.fold(0.0, f64::max)),
            long = f2(long),
            wide = f3(wide)
        ));
    }
    said
}
