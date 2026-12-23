//! gcode-sim: reads a 3-axis milling G-code program for a named control, removes material from a
//! stock block with the program's tools (Z-dexel), reports rapids and plunges into stock, writes the
//! machined part as a mesh and compares it with the model (CamCraftLabs#668, level 1), and rebuilds
//! a 2.5D part as an editable SolidCraft model (level 2, `rebuild`).
//! Provenance: our own code; control facts from ncfacts (manual and page in dialect.rs).

mod angles;
mod arc;
pub mod body;
mod calls;
pub mod collision;
pub mod comments;
pub mod comp;
mod comp_run;
mod comp_words;
pub mod cycle_time;
mod cycle_time_notes;
pub mod cycle_time_text;
pub mod cycles;
pub mod deviation;
pub mod dexel;
pub mod dialect;
pub mod fixture;
mod grbl;
mod grbl_block;
mod grblhal;
mod grblhal_block;
pub mod grid;
pub mod guess;
pub mod interp;
pub mod issue;
mod labels;
pub mod limits;
mod mach;
mod mach_modes;
mod main_tapping;
mod mazak;
mod mazak_words;
pub mod mesh;
pub mod model;
pub mod motion;
mod okuma;
mod okuma_motion;
mod okuma_sources;
pub mod operations;
mod options;
mod oword;
pub mod pace;
mod pace_rules;
pub mod plain_drill;
pub mod reach;
pub mod rebuild;
pub mod sim;
mod sinumerik;
mod sinumerik_lex;
mod sinumerik_motion;
mod subprogram;
pub mod surface;
pub mod thread_check;
pub mod thread_hole;
pub mod thread_mill;
pub mod threads;
pub mod tool_names;
pub mod tools;
mod transform;
mod transform_codes;
pub mod travel;
pub mod words;
pub mod write;
pub mod zip;

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::cycle_time::CycleTime;
use crate::deviation::{Deviation, Region};
use crate::dexel::{Dexel, Stock};
use crate::dialect::Dialect;
use crate::fixture::Fixture;
use crate::interp::{Options, Program};
use crate::issue::{Issue, Severity, Units};
use crate::model::Model;
use crate::reach::TravelReport;
use crate::sim::RunSummary;
use crate::tools::{AssumedAngles, Tool};
use crate::travel::Travel;

/// How the stock is given.
#[derive(Debug, Clone, PartialEq)]
pub enum StockSpec {
    /// A box, min and max corners (mm).
    Box(Stock),
    /// A size (mm), centred on X0 Y0 with its top at Z0.
    Size([f64; 3]),
    /// The model's box, grown by a margin in X and Y and on top (mm).
    Model { xy: f64, top: f64 },
}

/// Everything the run needs besides the program and the model.
#[derive(Debug, Clone)]
pub struct Config {
    pub control: String,
    pub stock: StockSpec,
    pub resolution: f64,
    /// The tools list, each under its own number ([`check_tool_keys`]); it wins over comments.
    pub tools: BTreeMap<u32, Tool>,
    pub units: Option<Units>,
    pub facts_dir: Option<PathBuf>,
    pub tolerance: f64,
    pub chord: f64,
    /// Regions whose uncut stock another setup removes.
    pub other_setup: Vec<Region>,
    /// Point angles for drills and spot drills that the program names without one (#54). The
    /// command line assumes none unless it is asked to.
    pub assumed: AssumedAngles,
    /// The travel of the machine; `None` does not check it (#18).
    pub travel: Option<Travel>,
}

/// What the run gives back.
pub struct Outcome {
    pub report: Report,
    pub dexel: Dexel,
    pub deviation: Option<Deviation>,
    /// The interpreted program (its issues are in the report).
    pub program: Program,
}

/// The JSON report.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub tool: &'static str,
    pub version: &'static str,
    pub program: String,
    pub control: String,
    /// The manual pages behind the control's rules.
    pub control_sources: Vec<String>,
    pub units: Option<Units>,
    pub stock_mm: Stock,
    pub resolution_mm: f64,
    pub work_offsets: Vec<String>,
    /// The program's extent and the check of the travel, when one is given (#18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub travel: Option<TravelReport>,
    pub run: RunSummary,
    pub errors: usize,
    pub warnings: usize,
    pub issues: Vec<Issue>,
    /// The model's box after placing (min and max corners, mm).
    pub model_box_mm: Option<[[f64; 3]; 2]>,
    pub deviation: Option<Deviation>,
    /// No error, and the deviation (when a model was given) within tolerance.
    pub pass: bool,
    /// The rebuilt model (`--rebuild`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rebuild: Option<rebuild::Rebuilt>,
    /// Where the program spends its time (#21), from the command line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<CycleTime>,
    pub limits: Vec<&'static str>,
}

/// What the simulation does not model (also in the decision file).
pub const LIMITS: &[&str] = &[
    "3 axes with a vertical tool; one material column per XY cell (Z-dexel): no undercut, T-slot or side cutter",
    "walls are placed to within half a cell: use a resolution at most the tolerance",
    "cutter compensation (G41/G42) is applied in G17 with the radius of tool D of the tools list; each case that is not followed is an error, and a wall that is too close on the other side of the tool is not found",
    "G10, G52, G92, macros, probing and calls to a program in another file are not applied; each is an error",
    "a subprogram in the same program is run (M98, Haas M97, O-word sub); a finding or a move in it has the line of the subprogram",
    "rotation (G68), mirror (G51.1, G101), polar (G16) and scaling (G51) are applied one at a time in the XY plane, on the controls whose facts give them; any other use, also together with cutter compensation, is an error",
    "all work offsets are taken as one zero (the program's work coordinates)",
    "the tool is taken to be above the stock after G53, G28, G30 and a tool change; a move of X or Y to a machine position with Z below the stock top is an error",
    "FANUC, Haas, Mazak and Okuma may read a number without a decimal point in the smallest unit (0.001 mm): each is an error, and the run took whole units",
    "the shank, the flute length and the holder are checked only for a tool whose line in the tools list gives them, and fixtures only as the boxes given; a holder has no upper end",
    "feeds and speeds are not checked",
    "the cycle time is an estimate: rapids and tool changes take the times that you give, or assumed ones, and acceleration, the spindle and the pecks of a drilling cycle have no time",
    "machine travel is checked only when it is given (--travel); rotary axes, the tool changer and what is on the table are not part of it",
    "threads are not drawn: a tap or a thread mill (tools list) is checked against its hole and pitch, 60 degree profile, and removes nothing; the hand of the thread and the spindle direction are not checked",
    "the stock bottom and the sides below the cut are not compared with the model",
];

/// At most this many issues of one rule are listed; the counts have them all.
pub const LIST_MAX: usize = 50;

/// Keeps the first [`LIST_MAX`] issues of each rule and adds a note with the full count.
fn cap(issues: Vec<Issue>) -> Vec<Issue> {
    let mut seen: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for i in issues {
        let n = seen.entry(i.rule).or_insert(0);
        *n += 1;
        if *n <= LIST_MAX {
            out.push(i);
        }
    }
    for (rule, n) in seen {
        if n > LIST_MAX {
            out.push(Issue {
                line: 0,
                severity: Severity::Note,
                rule,
                text: format!("{n} issues of this rule; the first {LIST_MAX} are listed"),
            });
        }
    }
    out
}

/// The sides where the model reaches out of the stock by more than `tol`. Only the columns of the
/// stock are compared, so a part that the stock cannot hold would pass without this.
fn outside_stock(m: &Model, s: &Stock, tol: f64) -> Option<String> {
    let mut out = Vec::new();
    for (k, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        for (sign, by) in [("-", s.min[k] - m.min[k]), ("+", m.max[k] - s.max[k])] {
            if by > tol {
                out.push(format!("{axis}{sign} by {by:.3} mm"));
            }
        }
    }
    (!out.is_empty()).then(|| {
        format!(
            "the model is outside the stock on {}: check --stock and --model-offset",
            out.join(", ")
        )
    })
}

/// Each tool of `Config::tools` is under its own number: the key is the number the program uses,
/// and every report names a tool by it, so a tool whose own number differs is refused (#54).
pub fn check_tool_keys(tools: &BTreeMap<u32, Tool>) -> Result<(), String> {
    match tools.iter().find(|(k, t)| **k != t.number) {
        Some((k, t)) => Err(format!(
            "tools list: the tool given as T{k} is tool T{}; give each tool under its own number",
            t.number
        )),
        None => Ok(()),
    }
}

/// Runs the program on the stock and, when a model is given, compares the result with it. A program
/// over the limits of [`limits`] is refused.
pub fn run(
    program: &str,
    name: &str,
    model: Option<&Model>,
    cfg: &Config,
) -> Result<Outcome, String> {
    run_with_fixtures(program, name, model, cfg, &[])
}

/// [`run`], with boxes that no part of a tool may go into (#17).
pub fn run_with_fixtures(
    program: &str,
    name: &str,
    model: Option<&Model>,
    cfg: &Config,
    fixtures: &[Fixture],
) -> Result<Outcome, String> {
    limits::check_program(program)?;
    cfg.assumed.check()?;
    check_tool_keys(&cfg.tools)?;
    let dialect = Dialect::by_name(&cfg.control)?;
    let known_codes = match &cfg.facts_dir {
        Some(dir) => Some(dialect::known_codes(dir, &dialect)?),
        None => None,
    };
    let opts = Options {
        default_units: cfg.units,
        chord_mm: cfg.chord,
        known_codes,
        assumed: cfg.assumed,
        tools: cfg.tools.clone(),
    };
    let travel = cfg.travel.as_ref();
    let mut prog = interp::interpret_on(program, &dialect, &opts, limits::MAX_MOVES, travel);
    let stock = match &cfg.stock {
        StockSpec::Box(s) => *s,
        StockSpec::Size(s) => Stock {
            min: [-s[0] / 2.0, -s[1] / 2.0, -s[2]],
            max: [s[0] / 2.0, s[1] / 2.0, 0.0],
        },
        StockSpec::Model { xy, top } => {
            let m = model.ok_or("--stock model needs --model")?;
            Stock {
                min: [m.min[0] - xy, m.min[1] - xy, m.min[2]],
                max: [m.max[0] + xy, m.max[1] + xy, m.max[2] + top],
            }
        }
    };
    let mut dexel = Dexel::new(&stock, cfg.resolution)?;
    let (summary, sim_issues) = sim::run_with_fixtures(&prog, &cfg.tools, fixtures, &mut dexel);
    let mut issues = std::mem::take(&mut prog.issues);
    issues.extend(sim_issues);
    if let Some(text) = model.and_then(|m| outside_stock(m, &stock, cfg.tolerance)) {
        issues.push(Issue {
            line: 0,
            severity: Severity::Error,
            rule: "model-outside-stock",
            text,
        });
    }
    issues.sort_by_key(|i| (i.severity, i.line));
    let deviation = model
        .map(|m| deviation::compare(&dexel, m, cfg.tolerance, &cfg.other_setup))
        .transpose()?;
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    let warnings = issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .count();
    let issues = cap(issues);
    let pass = errors == 0 && deviation.as_ref().is_none_or(|d| d.pass);
    let report = Report {
        tool: "gcode-sim",
        version: env!("CARGO_PKG_VERSION"),
        program: name.to_string(),
        control: dialect.name.to_string(),
        control_sources: dialect.sources.clone(),
        units: prog.units,
        stock_mm: stock,
        resolution_mm: cfg.resolution,
        work_offsets: prog.work_offsets.iter().cloned().collect(),
        travel: prog.travel.clone(),
        run: summary,
        errors,
        warnings,
        issues,
        model_box_mm: model.map(|m| [m.min, m.max]),
        deviation: deviation.clone(),
        pass,
        rebuild: None,
        time: None,
        limits: LIMITS.to_vec(),
    };
    Ok(Outcome {
        report,
        dexel,
        deviation,
        program: prog,
    })
}
