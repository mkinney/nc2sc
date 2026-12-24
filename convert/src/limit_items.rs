//! What a limit or a guess changed, as report items in front of the program's own issues, and what the
//! design shows of the run (#151). Provenance: our own code, moved from cut.rs.

use gcode_sim::catalog::{t, tr};
use gcode_sim::dexel::Stock;
use serde_json::{Value, json};

use crate::budget;
use crate::cut::{round, size};
use crate::design::FORMAT;
use crate::limits::{MAX_CELLS, MAX_MOVES, MAX_OPERATIONS};
use crate::options::ImportOptions;
use crate::part::Simulated;
use crate::report::item;
use crate::shown_path::{LEAST_POINTS, ShownPath};

/// The grid cells of the part that the page shows and of the one in the design.
fn cells(s: &Simulated) -> (f64, f64) {
    let view = s.dexel.cell;
    let design = s.in_design.as_ref().map_or(view, |d| d.cell);
    (round(view, 3), round(design, 3))
}

/// The run's own limits: the moves, the operations, the grid and the stock.
pub fn limit_items(
    opts: &ImportOptions,
    stock: &Stock,
    cell: f64,
    moves_cut: Option<usize>,
    ops_merged: bool,
) -> Vec<Value> {
    let mut items = Vec::new();
    if let Some(line) = moves_cut {
        let msg = tr!(
            "convert.limit_items.program_more_tool_moves",
            max_moves = MAX_MOVES,
            line = line
        );
        let at = tr!("convert.limit_items.line", line = line);
        items.push(item(
            "degraded",
            t("convert.limit_items.cut_short"),
            &at,
            &msg,
            "moves-cut-short",
        ));
    }
    if ops_merged {
        let msg = tr!(
            "convert.limit_items.program_more_operations_moves",
            max_operations = MAX_OPERATIONS
        );
        items.push(item(
            "degraded",
            t("convert.limit_items.operations_merged"),
            t("convert.limit_items.timeline"),
            &msg,
            "operations-merged",
        ));
    }
    if cell > opts.cell_mm {
        let msg = tr!(
            "convert.limit_items.grid_cell_not_asked",
            cell = cell,
            cell_mm = opts.cell_mm,
            stock = size(stock),
            max_cells = MAX_CELLS
        );
        items.push(item(
            "info",
            t("convert.limit_items.coarser_grid"),
            t("convert.limit_items.grid"),
            &msg,
            "cell-coarsened",
        ));
    }
    if opts.stock.is_none() {
        let msg = tr!(
            "convert.limit_items.no_stock_given_guess",
            stock = size(stock),
            min = format_args!("{:?}", stock.min.map(|v| round(v, 3))),
            max = format_args!("{:?}", stock.max.map(|v| round(v, 3)))
        );
        items.push(item(
            "info",
            t("convert.limit_items.stock_guessed"),
            t("convert.limit_items.stock"),
            &msg,
            "stock-guessed",
        ));
    }
    items
}

/// What is shown coarser than it was cut and checked: the part, and the toolpath.
pub fn shown_items(s: &Simulated, path: &ShownPath) -> Vec<Value> {
    let mut items = Vec::new();
    let (view, design) = cells(s);
    if design > s.cell {
        let msg = tr!(
            "convert.limit_items.part_coarser",
            cell = s.cell,
            count = s.triangles,
            design = design,
            view = view
        );
        items.push(item(
            "info",
            t("convert.limit_items.part_simplified"),
            t("convert.limit_items.part"),
            &msg,
            "part-coarsened",
        ));
    }
    let mut thinned = |msg: String| {
        items.push(item(
            "info",
            t("convert.limit_items.path_thinned"),
            t("convert.limit_items.toolpath"),
            &msg,
            "path-thinned",
        ));
    };
    if path.step > 1 {
        thinned(tr!(
            "convert.limit_items.path_points",
            step = path.step,
            least = LEAST_POINTS
        ));
    }
    if path.every > 1 {
        thinned(tr!("convert.limit_items.path_pieces", every = path.every));
    }
    items
}

/// What the design holds of the run, for the report's details.
pub fn shown_details(s: &Simulated, path: &ShownPath) -> Value {
    let (points, pieces) = path.shown();
    let mib = (s.memory + path.memory()) as f64 / f64::from(1 << 20);
    json!({
        "format": FORMAT,
        "part_cell_mm": cells(s).1,
        "path_points": path.all, "path_points_shown": points, "path_point_step": path.step,
        "path_pieces": path.count(), "path_pieces_shown": pieces, "path_piece_step": path.every,
        "update_mib": round(mib, 1), "update_mib_allowed": budget::SOLIDCRAFT_BYTES >> 20,
    })
}
