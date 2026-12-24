//! The English texts of `convert/src/limit_items.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("convert.limit_items.program_more_tool_moves", "The program has more than {max_moves} tool moves (an arc counts as its short chords): the cut result and the toolpath end at line {line}. The gcode-sim command line takes more."),
    ("convert.limit_items.line", "line {line}"),
    ("convert.limit_items.cut_short", "Cut short"),
    ("convert.limit_items.program_more_operations_moves", "The program has more than {max_operations} operations: the moves after operation {max_operations} are in its group."),
    ("convert.limit_items.operations_merged", "Operations merged"),
    ("convert.limit_items.timeline", "timeline"),
    ("convert.limit_items.grid_cell_not_asked", "The grid cell is {cell} mm, not the {cell_mm} mm asked for: a finer grid of this {stock} stock would have more than {max_cells} cells. Walls are placed to within half a cell."),
    ("convert.limit_items.coarser_grid", "Coarser grid"),
    ("convert.limit_items.grid", "grid"),
    ("convert.limit_items.no_stock_given_guess", "No stock was given: it is a guess from the tool paths, {stock} (corners {min} and {max} mm). Give the real stock for a true result."),
    ("convert.limit_items.stock_guessed", "Stock guessed"),
    ("convert.limit_items.stock", "stock"),
    ("convert.limit_items.part_coarser", "The stock was cut and checked on a {cell} mm grid. The part has {count} triangles there, too many for SolidCraft to open, so the design shows it on a {design} mm grid: its walls are placed to within half of that. The web page and its STL file show it on a {view} mm grid."),
    ("convert.limit_items.part_simplified", "Part shown coarser"),
    ("convert.limit_items.part", "part"),
    ("convert.limit_items.path_points", "In the SolidCraft design the path is shown with one point in {step}, because all of them are too many for SolidCraft to open; each run of cuts or rapids keeps its ends and at least {least} points. The simulation and the checks used every move."),
    ("convert.limit_items.path_pieces", "In the SolidCraft design the path is shown with one run of cuts or rapids in {every}, because all of them are too many for SolidCraft to open: the others are missing from the picture. The simulation and the checks used every move."),
    ("convert.limit_items.path_thinned", "Toolpath thinned"),
    ("convert.limit_items.toolpath", "toolpath"),
];
