//! The limits of a conversion (#19) and the grid size chosen from them. They fit SolidCraft's
//! importer plugins (`docs/plugins.md`, "Limits", v0.67: a design of at most 256 MiB, written at most
//! 1 MiB a call) and a browser tab, so the page and the plugin give the same design. The report says
//! when one of them changed a run. Provenance: our own numbers.

use gcode_sim::dexel::Stock;

/// The most bytes of the design handed over at once.
pub const WRITE_BYTES: usize = 1 << 20;
/// The JSON writer hands its text over once it holds this much.
pub const FLUSH_BYTES: usize = 512 << 10;
/// The largest design SolidCraft takes from an importer.
pub const MAX_DESIGN_BYTES: u64 = 256 << 20;
/// The largest program read.
pub const MAX_PROGRAM_BYTES: usize = 16 << 20;
/// The most tool moves (arcs count as their chords). They are cut as they are read, and not kept (#221).
pub const MAX_MOVES: usize = 1_000_000;
/// The most grid cells: 26 bytes each while the mesh is written (heights, lines, levels,
/// corners).
pub const MAX_CELLS: usize = 1_000_000;
/// The most work of a cut ([`gcode_sim::work`]), which bounds its time: 300,000 moves of a flat tool that
/// each cut every one of [`MAX_CELLS`] columns stay within it (a shank or a holder adds work of its own).
pub const MAX_WORK: u64 = 3_000_000_000_000;
/// The most triangles in the part's mesh for the page's view and the STL. A finely cut 3D surface has
/// up to eight triangles a cell; the part is then shown on a coarser grid (`part.rs`).
pub const MAX_TRIANGLES: u64 = 1_600_000;
/// The most in the design, whose mesh stays in [`crate::budget::PART_BYTES`]: three numbers each in a
/// list of 2^21 places.
pub const MAX_DESIGN_TRIANGLES: u64 = (1 << 21) / 3;
/// Heights closer than this (mm) are one level in the mesh, as on the command line.
pub const QUANT_MM: f64 = 0.001;
/// The most operations kept apart; the moves after the last one go into it.
pub const MAX_OPERATIONS: usize = 500;
/// The largest distance between an arc and its chords, as the command line's default (mm).
pub const CHORD_MM: f64 = 0.002;

/// The number of cells of `stock` at cell size `cell`.
pub fn cells(stock: &Stock, cell: f64) -> f64 {
    let w = (stock.max[0] - stock.min[0]) / cell;
    let h = (stock.max[1] - stock.min[1]) / cell;
    w.ceil() * h.ceil()
}

/// The cell size: `wanted`, or the smallest size of 0.001 mm steps whose grid has at most
/// [`MAX_CELLS`] cells.
pub fn cell_size(stock: &Stock, wanted: f64) -> f64 {
    if cells(stock, wanted) <= MAX_CELLS as f64 {
        return wanted;
    }
    let area = (stock.max[0] - stock.min[0]) * (stock.max[1] - stock.min[1]);
    let mut cell = ((area / MAX_CELLS as f64).sqrt() * 1000.0).ceil() / 1000.0;
    while cells(stock, cell) > MAX_CELLS as f64 {
        cell += 0.001;
    }
    cell
}

/// A cell for a mesh of `triangles` at `cell` to come down to `most`: they go with the number of
/// cells, so the cell grows by the square root of the excess, and 5 % more.
pub fn coarser_cell(cell: f64, triangles: u64, most: u64) -> f64 {
    let grow = (triangles as f64 / most as f64).sqrt() * 1.05;
    (cell * grow.max(1.05) * 1000.0).ceil() / 1000.0
}

/// The cell from `cell` to 5 % more whose grid goes past the stock the least: a part shown on a grid
/// that does not divide the stock is up to a cell too large.
pub fn dividing_cell(stock: &Stock, cell: f64) -> f64 {
    let sides = [0, 1].map(|k| stock.max[k] - stock.min[k]);
    let past = |c: f64| {
        let over = sides.map(|s| (s / c).ceil() * c - s);
        over[0].max(over[1])
    };
    let mut best = (past(cell), cell);
    for side in sides {
        let mut n = (side / cell).floor();
        while n >= 1.0 && side / n <= cell * 1.05 {
            // A hair more, so that rounding does not add a column.
            let c = side / n * (1.0 + 1e-12);
            if past(c) < best.0 {
                best = (past(c), c);
            }
            n -= 1.0;
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock(x: f64, y: f64) -> Stock {
        Stock {
            min: [0.0, 0.0, -10.0],
            max: [x, y, 0.0],
        }
    }

    #[test]
    fn a_small_stock_keeps_the_cell_asked_for() {
        assert_eq!(cell_size(&stock(60.0, 40.0), 0.1), 0.1);
    }

    #[test]
    fn a_large_stock_gets_a_coarser_cell_within_the_cap() {
        let s = stock(1000.0, 500.0);
        let c = cell_size(&s, 0.1);
        assert!(c > 0.1);
        assert!(cells(&s, c) <= MAX_CELLS as f64);
        assert!(
            cells(&s, c - 0.001) > MAX_CELLS as f64,
            "{c} is not the smallest"
        );
    }

    #[test]
    fn a_shown_part_is_as_large_as_the_stock() {
        for (x, y) in [(100.0, 100.0), (101.6, 63.5), (100.0, 60.0), (333.3, 71.7)] {
            for k in 0..200 {
                let cell = 0.2 + f64::from(k) * 0.001;
                let c = dividing_cell(&stock(x, y), cell);
                assert!((cell..=cell * 1.0501).contains(&c), "{x} {y} {cell}: {c}");
                let past = [x, y].map(|s| (s / c).ceil() * c - s);
                assert!(past[0].max(past[1]) < 0.05, "{x} {y} {cell}: {past:?}");
            }
        }
        // Coarser than the stock: nothing to divide.
        assert_eq!(dividing_cell(&stock(1.0, 1.0), 3.0), 3.0);
    }
}
