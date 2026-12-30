//! One conversion: the program read for its control (the facts compiled in) and cut on the stock
//! with its tools, with the report that says what was assumed and what a limit changed (#19).
//! Provenance: our own code on gcode-sim.

use std::collections::BTreeMap;

use gcode_sim::catalog::{t, tr};
use gcode_sim::cycle_time::Table;
use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::Dialect;
use gcode_sim::found::STOPS;
use gcode_sim::guess::guess_stock_in;
use gcode_sim::interp::Options;
use gcode_sim::issue::Severity;
use gcode_sim::limits::KEPT_MOVES;
use gcode_sim::mesh;
use gcode_sim::moves::{Again, Moves};
use gcode_sim::operations::Splitter;
use gcode_sim::tools::{self, Shape, Tool};
use serde_json::{Value, json};

use crate::design::{self, Parts, Written};
use crate::json::Writer;
use crate::limit_items::{limit_items, shown_details, shown_items};
use crate::limits::{CHORD_MM, MAX_MOVES, MAX_OPERATIONS, MAX_PROGRAM_BYTES, QUANT_MM};
use crate::options::ImportOptions;
use crate::part::simulate;
use crate::report::{clip, issue_items};
use crate::shown_path::{Pieces, ShownPath};
use crate::toolpath::Operation;
use crate::{Host, Refusal, budget, facts};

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
    pub ops: Vec<Operation>,
    pub tool_names: BTreeMap<u32, String>,
    /// The part for the page's view and the STL.
    pub dexel: Dexel,
    /// The part of the design, where its mesh has to be smaller (`part.rs`).
    in_design: Option<Dexel>,
    path: ShownPath,
    pub stock: Stock,
    /// A summary, the items to show the user and the details.
    pub report: Value,
    metadata: Value,
}

/// A tool as the group names and the report show it: `T3 flat 10 mm`.
pub fn tool_name(t: &Tool) -> String {
    let shape = match t.shape {
        Shape::Flat => gcode_sim::catalog::t("convert.cut.flat").to_string(),
        Shape::Ball => gcode_sim::catalog::t("convert.cut.ball").to_string(),
        Shape::Bull(r) => tr!("convert.cut.bull", radius = round(r, 3)),
        Shape::Drill(a) if t.assumed.is_some() => {
            tr!("convert.cut.drill_assumed", angle = round(a, 1))
        }
        Shape::Drill(a) => tr!("convert.cut.drill", angle = round(a, 1)),
        Shape::Chamfer(a, 0.0) => tr!("convert.cut.chamfer", angle = round(a, 1)),
        Shape::Chamfer(a, tip) => tr!(
            "convert.cut.chamfer_tip",
            angle = round(a, 1),
            tip = round(tip, 3)
        ),
        Shape::Tap(p) => tr!("convert.cut.tap_pitch", pitch = round(p, 4)),
        Shape::ThreadMill(p) => tr!("convert.cut.thread_mill_pitch", pitch = round(p, 4)),
    };
    tr!(
        "convert.cut.tool_name",
        tool = t.number,
        shape = shape,
        diameter = round(t.diameter, 3)
    )
}

pub(crate) fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

fn stock_json(s: &Stock) -> Value {
    json!({"min": s.min.map(|v| round(v, 4)), "max": s.max.map(|v| round(v, 4))})
}

pub(crate) fn size(s: &Stock) -> String {
    let d = |k: usize| round(s.max[k] - s.min[k], 3);
    tr!("convert.cut.size", x = d(0), y = d(1), z = d(2))
}

/// Reads the program and cuts it from its stock.
pub fn cut(
    text: &str,
    file_name: &str,
    opts: &ImportOptions,
    host: &mut dyn Host,
) -> Result<Cut, Refusal> {
    cut_with_moves(text, file_name, opts, host).map(|done| done.0)
}

/// [`cut`], also with the program's moves, which are not in the [`Cut`]: a long program is read again
/// for them (#221).
pub fn cut_with_moves<'a>(
    text: &'a str,
    file_name: &str,
    opts: &ImportOptions,
    host: &mut dyn Host,
) -> Result<(Cut, Again<'a>), Refusal> {
    if text.len() > MAX_PROGRAM_BYTES {
        return Err(Refusal::Unsupported(tr!(
            "convert.cut.program_larger_mib",
            max_program_bytes = MAX_PROGRAM_BYTES >> 20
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
    host.progress(0.2, t("convert.cut.reading_program"));
    let o = Options {
        default_units: opts.units,
        chord_mm: CHORD_MM,
        known_codes: Some(known),
        assumed: opts.assumed,
        tools: opts.tools.clone(),
    };
    let (mut prog, again) = Again::survey(text, &dialect, &o, MAX_MOVES, None, KEPT_MOVES);
    let moves = Moves::Again(&again);
    if moves.is_empty() {
        let why = tr!("convert.cut.no_tool_moves_converter", file_name = file_name);
        return Err(Refusal::Unsupported(why));
    }
    if host.cancelled() {
        return Err(Refusal::Cancelled);
    }
    let mut tools = prog.comment_tools.clone();
    tools.extend(opts.tools.iter().map(|(n, t)| (*n, t.clone())));
    let guessed = opts.stock.is_none();
    let no_guess = t("convert.cut.no_cut_known_tool");
    let stock = opts
        .stock
        .or_else(|| guess_stock_in(&moves, &tools))
        .ok_or_else(|| Refusal::Unsupported(no_guess.into()))?;
    let mut issues = std::mem::take(&mut prog.issues);
    // One walk over the moves cuts the stock, and makes the operations, the time and the pieces.
    let mut split = Splitter::new(text, &prog, MAX_OPERATIONS);
    let mut time = Table::new(&prog, &moves, &opts.machine);
    let mut pieces = Pieces::new(stock.max[2]);
    let mut s = simulate((&prog, &moves), opts, &stock, host, &mut |i, m, met| {
        split.see(i, m);
        time.see(split.ops(), (i, m), met);
        pieces.see(split.ops().len(), m);
    })?;
    let (ops, ops_merged) = split.finish();
    let path = ShownPath::new(pieces, &moves, &ops, budget::path(s.memory));

    issues.append(std::mem::take(&mut s.issues));
    issues.sort();
    let count = |v: Severity| issues.count(v);
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let moves_cut = issues.iter().find(|i| i.rule == "too-many-moves");
    let moves_cut = moves_cut.map(|i| i.line);
    // The cut result does not have the whole program, whatever ended the run.
    let stopped = issues.iter().find(|i| STOPS.contains(&i.rule));
    let stopped = stopped.map(|i| i.line);
    let mut items = limit_items(opts, &stock, s.cell, moves_cut, ops_merged);
    items.extend(shown_items(&s, &path));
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
    let mut time = time.finish(&ops, errors);
    let time_tools = time.by_tool.len();
    time.by_tool.truncate(LISTED);
    time.by_operation.truncate(LISTED);
    let guess_note = if guessed {
        t("convert.cut.guess_note")
    } else {
        ""
    };
    let description = tr!(
        "convert.cut.opened_nc2sc_from_read",
        version = VERSION,
        file_name = file_name,
        dialect = dialect.name,
        stock = size(&stock),
        guess_note = guess_note,
        cell = s.cell,
        errors = errors
    );
    let metadata = json!({
        "description": clip(&description, 4000),
        METADATA_KEY: {
            "version": VERSION, "program": file_name, "control": dialect.name,
            "stock_mm": stock_json(&stock), "stock_guessed": guessed, "cell_mm": s.cell,
            "errors": errors, "warnings": warnings,
            "tools": tools_list, "operations": ops_list, "cut_short": stopped.is_some(),
        }
    });
    let short = if stopped.is_some() {
        t("convert.cut.cut_short_summary")
    } else {
        ""
    };
    let more = if ops_merged {
        t("convert.cut.more_than")
    } else {
        ""
    };
    let summary = tr!(
        "convert.cut.operations_moves_errors_warnings",
        short = short,
        file_name = clip(file_name, 60),
        dialect = dialect.name,
        more = more,
        operations = ops.len(),
        moves = moves.len(),
        errors = errors,
        warnings = warnings,
        stock = size(&stock),
        guess_note = guess_note
    );
    let report = json!({
        "summary": clip(&summary, 240),
        "items": items,
        "details": {
            "version": VERSION, "program": file_name, "control": dialect.name,
            "units": prog.units, "stock_mm": stock_json(&stock), "stock_guessed": guessed,
            "cell_mm": s.cell, "cell_mm_asked": opts.cell_mm,
            "errors": errors, "warnings": warnings, "run": s.run,
            "moves_stopped_at_line": stopped, "operations_merged": ops_merged,
            "operations": ops_list, "tools": tools_list,
            "operations_count": ops.len(), "tools_count": tools.len(),
            "time": time, "time_tools_count": time_tools, "design": shown_details(&s, &path),
        }
    });
    let tool_names = tools.values().map(|t| (t.number, tool_name(t))).collect();
    let done = Cut {
        file_name: file_name.into(),
        ops,
        tool_names,
        dexel: s.dexel,
        in_design: s.in_design,
        path,
        stock,
        report,
        metadata,
    };
    Ok((done, again))
}

impl Cut {
    /// Writes the SolidCraft design to `host`.
    pub fn write_design(&self, host: &mut dyn Host) -> Result<Written, Refusal> {
        let parts = Parts {
            file_name: &self.file_name,
            dexel: self.in_design.as_ref().unwrap_or(&self.dexel),
            path: &self.path,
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
