//! The strip at the +X and the +Y side of a stock that the cell does not divide: the centre of its
//! last, partial cell is outside the stock, so the check has no column there. The stock's side
//! itself is looked at instead, and a cut there that the features leave out is reported (#94).
//! Provenance: our own check.

use super::Floor;
use super::check::cut;
use super::holes::Hole;
use crate::catalog::{f2, f3, tr};
use crate::dexel::Dexel;
use crate::edges::Edges;
use crate::sim::start;
use crate::{Config, Outcome};

/// How far inside the stock's side the look is, in cells: a tool that only touches the side, to
/// the rounding of the program's numbers, cuts nothing there.
const IN: f64 = 0.02;

/// How many columns the row has for each cell. With one for each cell, a cut narrower than a cell
/// could be between two of them, or between the first one and the corner of the stock.
const PER_CELL: usize = 8;

/// One row of columns along a side, each with its centre just inside that side. `axis` is the axis
/// that the side is across; the row starts and ends as near to the two other sides.
fn row(sim: &Dexel, axis: usize) -> Dexel {
    let inset = IN * sim.cell;
    let end = sim.far.map(|f| f - inset);
    let along = 1 - axis;
    let long = end[along] - [sim.x0, sim.y0][along] - inset;
    let steps = (long / sim.cell * PER_CELL as f64).ceil().max(1.0);
    // At most `sim.cell / PER_CELL`, and such that both ends have a column.
    let cell = long / steps;
    let n = steps as usize + 1;
    let mut count = [1, 1];
    count[along] = n;
    // The last centre is at `end`, on both axes.
    let origin = [0, 1].map(|k| end[k] - (count[k] as f64 - 0.5) * cell);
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
    }
}

/// One text for each side with a cut that neither the features have nor the check compares.
pub fn not_compared(out: &Outcome, cfg: &Config, floors: &[Floor], holes: &[Hole]) -> Vec<String> {
    let sim = &out.dexel;
    let mut said = Vec::new();
    for (axis, name) in ["+X", "+Y"].into_iter().enumerate() {
        let (count, inside) = ([sim.nx, sim.ny][axis], sim.inside[axis]);
        if inside >= count {
            continue;
        }
        let mut real = row(sim, axis);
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
        // As in the check, the end of a cut is placed to a cell.
        let round = |k: usize| k.saturating_sub(PER_CELL)..(k + PER_CELL + 1).min(made.h.len());
        let left: Vec<usize> = (0..made.h.len())
            .filter(|k| {
                real.h[*k] + cfg.tolerance
                    < made.h[round(*k)].iter().copied().fold(f64::MAX, f64::min)
            })
            .collect();
        let lines = left.iter().map(|k| real.line[*k]);
        let (Some(a), Some(b)) = (lines.clone().min(), lines.max()) else {
            continue;
        };
        // A column stands for the cell round it, the two at the ends for what is inside the stock.
        let ends =
            (left.first() == Some(&0)) as u8 + (left.last() == Some(&(made.h.len() - 1))) as u8;
        let long =
            left.len() as f64 * made.cell + f64::from(ends) * (IN * sim.cell - 0.5 * made.cell);
        let deepest = left.iter().map(|k| made.h[*k] - real.h[*k]);
        let origin = [sim.x0, sim.y0][axis];
        let wide = sim.far[axis] - (origin + (inside as f64 - 0.5) * sim.cell);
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
