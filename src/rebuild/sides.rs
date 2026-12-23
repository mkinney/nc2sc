//! The strip at the +X and the +Y side of a stock that the cell does not divide: the centre of its
//! last, partial cell is outside the stock, so the check has no column there. The stock's side
//! itself is looked at instead, and a cut there that the features leave out is reported (#94).
//! Provenance: our own check.

use super::Floor;
use super::check::cut;
use super::holes::Hole;
use crate::dexel::Dexel;
use crate::sim::start;
use crate::{Config, Outcome};

/// How far inside the stock's side the look is, in cells: a tool that only touches the side, to
/// the rounding of the program's numbers, cuts nothing there.
const IN: f64 = 0.02;

/// One row of columns along a side, each with its centre just inside that side. `axis` is the axis
/// that the side is across; the row ends as near to the other far side.
fn row(sim: &Dexel, axis: usize) -> Dexel {
    let end = sim.far.map(|f| f - IN * sim.cell);
    let along = 1 - axis;
    let first = [sim.x0, sim.y0][along];
    let n = (((end[along] - first) / sim.cell).floor().max(0.0) as usize + 1)
        .min([sim.nx, sim.ny][along]);
    let mut count = [1, 1];
    count[along] = n;
    // The last centre is at `end`, on both axes.
    let origin = [0, 1].map(|k| end[k] - (count[k] as f64 - 0.5) * sim.cell);
    Dexel {
        x0: origin[0],
        y0: origin[1],
        cell: sim.cell,
        nx: count[0],
        ny: count[1],
        inside: count,
        far: sim.far,
        bottom: sim.bottom,
        top: sim.top,
        h: vec![sim.top; n],
        line: vec![0; n],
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
        let round = |k: usize| k.saturating_sub(1)..(k + 2).min(made.h.len());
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
        let deepest = left.iter().map(|k| made.h[*k] - real.h[*k]);
        let origin = [sim.x0, sim.y0][axis];
        let wide = sim.far[axis] - (origin + (inside as f64 - 0.5) * sim.cell);
        said.push(format!(
            "the {name} side of the stock, lines {a} to {b}: a cut up to {:.3} mm deep and {:.2} mm long that the model does not have. The cell does not divide the stock, so a cut less than {wide:.3} mm in from this side is not in the check: use a finer --res that divides the stock (the check is as coarse as its cell, and does not see a cut that is in no column)",
            deepest.fold(0.0, f64::max),
            left.len() as f64 * sim.cell
        ));
    }
    said
}
