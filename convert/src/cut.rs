//! One conversion: the program read for its control (the facts compiled in) and cut on the stock
//! with its tools, with the report that says what was assumed and what a limit changed (#19).
//! Provenance: our own code on gcode-sim.

use std::collections::BTreeMap;

use gcode_sim::cycle_time::cycle_time;
use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::Dialect;
use gcode_sim::guess::guess_stock;
use gcode_sim::interp::{Options, Program, interpret_up_to};
use gcode_sim::issue::{Issue, Severity};
use gcode_sim::surface::Surface;
use gcode_sim::tools::{self, Shape, Tool};
use gcode_sim::{mesh, sim};
use serde_json::{Value, json};

use crate::design::{self, Parts, Written};
use crate::json::Writer;
use crate::limits::{
    self, CHORD_MM, MAX_CELLS, MAX_MOVES, MAX_OPERATIONS, MAX_PROGRAM_BYTES, MAX_TRIANGLES,
    QUANT_MM,
};
use crate::options::ImportOptions;
use crate::report::{clip, issue_items, item};
use crate::toolpath::{Operation, operations};
use crate::{Host, Refusal, facts};

/// The converter's version, in the design properties and the report.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The design properties key of our own data (reverse DNS, as SolidCraft asks).
pub const METADATA_KEY: &str = "io.github.mkinney.nc2sc";
/// At most this many operations and tools are listed in the design properties and the details;
/// the details give the true counts as `operations_count` and `tools_count`.
const LISTED: usize = 100;

/// A program cut from its stock: everything the design, the STL and a view are made from.
#[derive(Debug)]
pub struct Cut {
    pub file_name: String,
    pub prog: Program,
    pub ops: Vec<Operation>,
    pub tool_names: BTreeMap<u32, String>,
    pub dexel: Dexel,
    pub stock: Stock,
    /// A summary, the items to show the user and the details.
    pub report: Value,
    metadata: Value,
}

/// A tool as the group names and the report show it: `T3 flat 10 mm`.
pub fn tool_name(t: &Tool) -> String {
    let shape = match t.shape {
        Shape::Flat => "flat".to_string(),
        Shape::Ball => "ball".to_string(),
        Shape::Bull(r) => format!("bull r{}", round(r, 3)),
        Shape::Drill(a) if t.assumed.is_some() => format!("drill {}° assumed", round(a, 1)),
        Shape::Drill(a) => format!("drill {}°", round(a, 1)),
        Shape::Chamfer(a) => format!("chamfer {}°", round(a, 1)),
        Shape::Tap(p) => format!("tap pitch {}", round(p, 4)),
        Shape::ThreadMill(p) => format!("thread mill pitch {}", round(p, 4)),
    };
    format!("T{} {shape} {} mm", t.number, round(t.diameter, 3))
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

fn stock_json(s: &Stock) -> Value {
    json!({"min": s.min.map(|v| round(v, 4)), "max": s.max.map(|v| round(v, 4))})
}

fn size(s: &Stock) -> String {
    let d = |k: usize| round(s.max[k] - s.min[k], 3);
    format!("{} x {} x {} mm", d(0), d(1), d(2))
}

/// What the stock simulation gave, and how fine its grid is.
struct Simulated {
    dexel: Dexel,
    run: sim::RunSummary,
    issues: Vec<Issue>,
    cell: f64,
    /// The mesh size at a finer grid, when that mesh was too large.
    too_many_triangles: Option<u64>,
}

/// Cuts the stock; a grid whose mesh is too large to hand over is made coarser (#19).
fn simulate(
    prog: &Program,
    opts: &ImportOptions,
    stock: &Stock,
    host: &mut dyn Host,
) -> Result<Simulated, Refusal> {
    let mut cell = limits::cell_size(stock, opts.cell_mm);
    let mut too_many_triangles = None;
    host.progress(0.4, "Cutting the stock");
    loop {
        let mut dexel = Dexel::new(stock, cell).map_err(|e| Refusal::invalid("stock", e))?;
        let (run, issues) = sim::run(prog, &opts.tools, &mut dexel);
        if host.cancelled() {
            return Err(Refusal::Cancelled);
        }
        let triangles = Surface::new(&dexel, QUANT_MM).triangles();
        if triangles <= MAX_TRIANGLES {
            return Ok(Simulated {
                dexel,
                run,
                issues,
                cell,
                too_many_triangles,
            });
        }
        too_many_triangles.get_or_insert(triangles);
        cell = limits::coarser_cell(cell, triangles);
        host.progress(0.4, "Cutting the stock again on a coarser grid");
    }
}

/// What a limit or a guess changed, as report items in front of the program's own issues.
fn limit_items(
    opts: &ImportOptions,
    stock: &Stock,
    sim: (f64, Option<u64>),
    moves_cut: Option<usize>,
    ops_merged: bool,
) -> Vec<Value> {
    let mut items = Vec::new();
    if let Some(line) = moves_cut {
        let msg = format!(
            "The program has more than {MAX_MOVES} tool moves (an arc counts as its short chords): the cut result and the toolpath end at line {line}. The gcode-sim command line takes more."
        );
        let at = format!("line {line}");
        items.push(item("degraded", "Cut short", &at, &msg, "moves-cut-short"));
    }
    if ops_merged {
        let msg = format!(
            "The program has more than {MAX_OPERATIONS} operations: the moves after operation {MAX_OPERATIONS} are in its group."
        );
        let code = "operations-merged";
        items.push(item(
            "degraded",
            "Operations merged",
            "timeline",
            &msg,
            code,
        ));
    }
    let (cell, too_many_triangles) = sim;
    if cell > opts.cell_mm {
        let why = match too_many_triangles {
            Some(n) => {
                format!(
                    "at a finer cell the mesh had {n} triangles, more than the {MAX_TRIANGLES} allowed"
                )
            }
            None => format!(
                "a finer grid of this {} stock would have more than {MAX_CELLS} cells",
                size(stock)
            ),
        };
        let msg = format!(
            "The grid cell is {cell} mm, not the {} mm asked for: {why}. Walls are placed to within half a cell.",
            opts.cell_mm
        );
        items.push(item("info", "Coarser grid", "grid", &msg, "cell-coarsened"));
    }
    if opts.stock.is_none() {
        let msg = format!(
            "No stock was given: it is a guess from the tool paths, {} (corners {:?} and {:?} mm). Give the real stock for a true result.",
            size(stock),
            stock.min.map(|v| round(v, 3)),
            stock.max.map(|v| round(v, 3))
        );
        items.push(item(
            "info",
            "Stock guessed",
            "stock",
            &msg,
            "stock-guessed",
        ));
    }
    items
}

/// Reads the program and cuts it from its stock.
pub fn cut(
    text: &str,
    file_name: &str,
    opts: &ImportOptions,
    host: &mut dyn Host,
) -> Result<Cut, Refusal> {
    if text.len() > MAX_PROGRAM_BYTES {
        return Err(Refusal::Unsupported(format!(
            "the program is larger than {} MiB",
            MAX_PROGRAM_BYTES >> 20
        )));
    }
    gcode_sim::limits::check_lines(text).map_err(Refusal::Unsupported)?;
    let dialect = Dialect::by_name(&opts.control).map_err(|e| Refusal::invalid("control", e))?;
    // The engine's own check, for a caller that fills the options without `options::parse`.
    let angles = [
        ("drill_angle", opts.assumed.drill),
        ("spot_angle", opts.assumed.spot),
    ];
    for (field, a) in angles.iter().filter_map(|(f, a)| Some((*f, (*a)?))) {
        tools::angle(field, a).map_err(|e| Refusal::invalid(field, e))?;
    }
    gcode_sim::check_tool_keys(&opts.tools).map_err(|e| Refusal::invalid("tools", e))?;
    let known = facts::known_codes(&dialect).map_err(Refusal::Host)?;
    host.progress(0.2, "Reading the program");
    let o = Options {
        default_units: opts.units,
        chord_mm: CHORD_MM,
        known_codes: Some(known),
        assumed: opts.assumed,
        tools: opts.tools.clone(),
    };
    let mut prog = interpret_up_to(text, &dialect, &o, MAX_MOVES);
    let (ops, ops_merged) = operations(text, &prog);
    if prog.moves.is_empty() {
        let why = format!("{file_name} has no tool moves that the converter can show");
        return Err(Refusal::Unsupported(why));
    }
    if host.cancelled() {
        return Err(Refusal::Cancelled);
    }
    let mut tools = prog.comment_tools.clone();
    tools.extend(opts.tools.iter().map(|(n, t)| (*n, t.clone())));
    let guessed = opts.stock.is_none();
    let no_guess = "there is no cut with a known tool shape to guess the stock from: give the stock, and a tool table if the program does not describe its tools";
    let stock = opts
        .stock
        .or_else(|| guess_stock(&prog, &tools))
        .ok_or_else(|| Refusal::Unsupported(no_guess.into()))?;
    let s = simulate(&prog, opts, &stock, host)?;

    let mut issues = std::mem::take(&mut prog.issues);
    issues.extend(s.issues);
    issues.sort_by_key(|i| (i.severity, i.line));
    let count = |v: Severity| issues.iter().filter(|i| i.severity == v).count();
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let moves_cut = issues.iter().find(|i| i.rule == "too-many-moves");
    let moves_cut = moves_cut.map(|i| i.line);
    let sim = (s.cell, s.too_many_triangles);
    let mut items = limit_items(opts, &stock, sim, moves_cut, ops_merged);
    items.extend(issue_items(&issues));

    let tools_list: Vec<Value> = tools
        .values()
        .take(LISTED)
        .map(|t| json!({"name": tool_name(t), "number": t.number, "diameter_mm": t.diameter, "from": clip(&t.origin, 120)}))
        .collect();
    let ops_list: Vec<Value> = ops
        .iter()
        .take(LISTED)
        .map(|op| json!({"name": op.name, "tool": op.tool, "first_line": op.first_line, "moves": op.moves.len()}))
        .collect();
    let mut time = cycle_time(&prog, &s.run.met, &ops, &opts.machine, errors);
    let time_tools = time.by_tool.len();
    time.by_tool.truncate(LISTED);
    time.by_operation.truncate(LISTED);
    let guess_note = if guessed { " (guessed)" } else { "" };
    let description = format!(
        "Opened by nc2sc {VERSION} from {file_name}, read for a {} control: the cut result simulated on a {} stock{guess_note} with a {} mm grid, and the toolpath. {errors} errors. A simulation, not a model: check it before you cut.",
        dialect.name,
        size(&stock),
        s.cell
    );
    let metadata = json!({
        "description": clip(&description, 4000),
        METADATA_KEY: {
            "version": VERSION, "program": file_name, "control": dialect.name,
            "stock_mm": stock_json(&stock), "stock_guessed": guessed, "cell_mm": s.cell,
            "errors": errors, "warnings": warnings,
            "tools": tools_list, "operations": ops_list, "cut_short": moves_cut.is_some(),
        }
    });
    let short = if moves_cut.is_some() {
        "Cut short. "
    } else {
        ""
    };
    let more = if ops_merged { "more than " } else { "" };
    let summary = format!(
        "{short}{} on {}: {more}{} operations, {} moves, {errors} errors, {warnings} warnings. Simulated on a {} stock{guess_note}.",
        clip(file_name, 60),
        dialect.name,
        ops.len(),
        prog.moves.len(),
        size(&stock),
    );
    let report = json!({
        "summary": clip(&summary, 240),
        "items": items,
        "details": {
            "version": VERSION, "program": file_name, "control": dialect.name,
            "units": prog.units, "stock_mm": stock_json(&stock), "stock_guessed": guessed,
            "cell_mm": s.cell, "cell_mm_asked": opts.cell_mm,
            "errors": errors, "warnings": warnings, "run": s.run,
            "moves_stopped_at_line": moves_cut, "operations_merged": ops_merged,
            "operations": ops_list, "tools": tools_list,
            "operations_count": ops.len(), "tools_count": tools.len(),
            "time": time, "time_tools_count": time_tools,
        }
    });
    let tool_names = tools.values().map(|t| (t.number, tool_name(t))).collect();
    Ok(Cut {
        file_name: file_name.into(),
        prog,
        ops,
        tool_names,
        dexel: s.dexel,
        stock,
        report,
        metadata,
    })
}

impl Cut {
    /// Writes the SolidCraft design to `host`.
    pub fn write_design(&self, host: &mut dyn Host) -> Result<Written, Refusal> {
        let parts = Parts {
            file_name: &self.file_name,
            dexel: &self.dexel,
            prog: &self.prog,
            ops: &self.ops,
            tool_names: &self.tool_names,
            metadata: &self.metadata,
        };
        design::write(Writer::new(host), &parts)
    }

    /// The machined part as a binary STL, the same as the command line's `.part.stl`.
    pub fn stl(&self) -> Vec<u8> {
        gcode_sim::write::stl(&mesh::part(&self.dexel, QUANT_MM))
    }
}
