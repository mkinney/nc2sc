//! Cuts the stock once, on the finest grid allowed, and makes from that result the part to show: the
//! same columns on a coarser grid where its mesh would be too large (#19, #151). The checks are those
//! of the fine grid, whatever is shown.
//! Provenance: our own code on gcode-sim.

use std::cell::Cell;

use gcode_sim::catalog::t;
use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::found::Findings;
use gcode_sim::interp::{Move, Program};
use gcode_sim::moves::Moves;
use gcode_sim::sim::{self, Met};
use gcode_sim::surface::Surface;
use gcode_sim::work::Watch;

use crate::budget;
use crate::limits::{self, MAX_DESIGN_TRIANGLES, MAX_TRIANGLES, QUANT_MM};
use crate::options::ImportOptions;
use crate::{Host, Refusal};

/// What the stock simulation gave, and the part to show.
pub struct Simulated {
    /// The part for the page's view and the STL.
    pub dexel: Dexel,
    /// The part of the design, where it is not the same.
    pub in_design: Option<Dexel>,
    pub run: sim::RunSummary,
    pub issues: Findings,
    /// The cell that the stock was cut and checked with.
    pub cell: f64,
    /// The triangles of the part at that cell.
    pub triangles: u64,
    /// SolidCraft's memory for the design's mesh (`budget.rs`).
    pub memory: usize,
}

/// `fine` on a grid of `cell`: each new column is as high as the fine one at its centre, which is
/// what a simulation at `cell` gives, to within half a fine cell.
fn coarser(fine: &Dexel, stock: &Stock, cell: f64) -> Result<Dexel, Refusal> {
    let mut d = Dexel::new(stock, cell).map_err(|e| Refusal::invalid("stock", e))?;
    for j in 0..d.ny {
        for i in 0..d.nx {
            // The last centre can be past the fine grid.
            let (x, y) = d.centre(i, j);
            let near =
                |v: f64, origin: f64, n: usize| (((v - origin) / fine.cell) as usize).min(n - 1);
            let from = near(y, fine.y0, fine.ny) * fine.nx + near(x, fine.x0, fine.nx);
            d.h[j * d.nx + i] = fine.h[from];
            d.line[j * d.nx + i] = fine.line[from];
        }
    }
    Ok(d)
}

/// The points and triangles of a mesh.
type Size = (usize, u64);

fn mesh(d: &Dexel) -> Size {
    let s = Surface::new(d, QUANT_MM);
    (s.points(), s.triangles())
}

/// `fine` on the finest grid whose mesh `fits`, with that mesh's size; `None` when its own fits.
fn fitting(
    fine: &Dexel,
    stock: &Stock,
    of_fine: Size,
    most: u64,
    fits: impl Fn(Size) -> bool,
) -> Result<Option<(Dexel, Size)>, Refusal> {
    let (mut cell, mut size, mut made) = (fine.cell, of_fine, None);
    while !fits(size) {
        cell = limits::dividing_cell(stock, limits::coarser_cell(cell, size.1, most));
        let d = coarser(fine, stock, cell)?;
        size = mesh(&d);
        made = Some((d, size));
    }
    Ok(made)
}

/// Cuts the stock with every move of the program, and fits the part to what is handed over. `after` sees
/// each move once it is cut; when the user presses Cancel, no more moves are read.
pub fn simulate(
    (prog, moves): (&Program, &Moves),
    opts: &ImportOptions,
    stock: &Stock,
    host: &mut dyn Host,
    after: &mut dyn FnMut(usize, &Move, Met),
) -> Result<Simulated, Refusal> {
    let cell = limits::cell_size(stock, opts.cell_mm);
    host.progress(0.4, t("convert.cut.cutting_stock"));
    let mut fine = Dexel::new(stock, cell).map_err(|e| Refusal::invalid("stock", e))?;
    let cancelled = Cell::new(false);
    let mut goes_on = |done: f64| {
        host.progress(0.4 + 0.2 * done as f32, t("convert.cut.cutting_stock"));
        cancelled.set(host.cancelled());
        !cancelled.get()
    };
    let watch = Watch::new(limits::MAX_WORK, &mut goes_on);
    let mut see = |i: usize, m: &Move, met: Met| {
        after(i, m, met);
        !cancelled.get()
    };
    let (run, issues) = sim::run_moves(
        prog,
        moves,
        &opts.tools,
        &[],
        &mut fine,
        watch,
        Some(&mut see),
    );
    if cancelled.get() || host.cancelled() {
        return Err(Refusal::Cancelled);
    }
    let size = mesh(&fine);
    let in_budget = |(points, triangles)| budget::part(points, triangles) <= budget::PART_BYTES;
    let design = fitting(&fine, stock, size, MAX_DESIGN_TRIANGLES, in_budget)?;
    let shown = fitting(&fine, stock, size, MAX_TRIANGLES, |(_, t)| {
        t <= MAX_TRIANGLES
    })?;
    let (points, triangles) = design.as_ref().map_or(size, |d| d.1);
    Ok(Simulated {
        dexel: shown.map_or(fine, |s| s.0),
        in_design: design.map(|d| d.0),
        run,
        issues,
        cell,
        triangles: size.1,
        memory: budget::part(points, triangles),
    })
}
