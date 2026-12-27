//! gcode-sim: reads a 3-axis milling G-code program for a named control, removes material from a
//! stock block, or from a bar that an A axis turns between the cuts (`rotary`), with the program's
//! tools (Z-dexel), reports rapids and plunges into stock, writes the machined part as a mesh and
//! compares it with the model (CamCraftLabs#668, level 1), and rebuilds a 2.5D part as an editable
//! SolidCraft model (level 2, `rebuild`).
//! Provenance: our own code; control facts from ncfacts (manual and page in dialect.rs).

mod after_end;
mod angles;
mod arc;
mod arc_doubt;
mod arc_far;
mod arc_offset;
mod below;
mod block_codes;
mod block_m_codes;
mod block_skip;
mod block_words;
pub mod body;
mod calls;
pub mod catalog;
mod coarse;
pub mod collision;
pub mod comments;
pub mod comp;
mod comp_run;
mod comp_words;
mod cycle_block;
mod cycle_hold;
mod cycle_level;
mod cycle_start;
pub mod cycle_time;
mod cycle_time_notes;
pub mod cycle_time_text;
pub mod cycles;
pub mod deviation;
pub mod dexel;
pub mod dialect;
pub mod dogleg;
mod dwell;
mod edges;
mod feed_unset;
pub mod fixture;
mod flow;
mod flow_index;
mod formula;
pub mod found;
mod g53_mode;
mod grbl;
mod grbl_block;
mod grblhal;
mod grblhal_block;
pub mod grid;
pub mod guess;
pub mod interp;
mod interp_run;
mod inverse_time;
pub mod issue;
mod labels;
mod length_cancel;
mod length_offsets;
pub mod limits;
mod line_ends;
mod lost_words;
mod m_codes;
mod mach;
mod mach_modes;
mod macro_call;
mod macro_line;
mod macro_text;
mod main_tapping;
mod mazak;
mod mazak_words;
pub mod mesh;
mod modal_groups;
pub mod model;
pub mod motion;
mod offset_p;
mod offsets;
mod okuma;
mod okuma_line;
mod okuma_motion;
mod okuma_skip;
mod okuma_sources;
pub mod operations;
mod options;
pub mod outputs;
mod own_words;
pub mod oword;
pub mod pace;
mod pace_rules;
pub mod plain_drill;
pub mod reach;
pub mod rebuild;
mod repeat;
pub mod rotary;
mod shared_p;
pub mod shown;
pub mod sim;
mod sim_tools;
mod sinumerik;
mod sinumerik_lex;
mod sinumerik_motion;
pub mod spindle;
mod start_modes;
mod subprogram;
pub mod surface;
mod tap_comment;
pub mod tap_feed;
pub mod thread_check;
pub mod thread_hole;
pub mod thread_mill;
mod thread_way;
pub mod threads;
pub mod tool_names;
pub mod tools;
mod transform;
mod transform_codes;
mod transform_tell;
pub mod travel;
mod two_centres;
mod unused_words;
mod variables;
pub mod words;
pub mod work;
pub mod write;
pub mod zip;

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::catalog::{f3, t};
use serde::Serialize;

use crate::cycle_time::CycleTime;
use crate::deviation::{Deviation, Region};
use crate::dexel::{Dexel, Stock};
use crate::dialect::Dialect;
use crate::fixture::Fixture;
use crate::found::Findings;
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
    /// The bar in a rotary axis (#13).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<rotary::BarReport>,
    pub limits: Vec<&'static str>,
}

/// What the simulation does not model (also in the decision file), as ids of the catalog.
pub const LIMITS: &[&str] = &[
    "lib.axes_vertical_tool_material",
    "lib.walls_placed_within_half",
    "lib.cutter_compensation_g41_g42",
    "lib.g10_g52_g92_macros",
    "lib.subprogram_same_program_run",
    "lib.rotation_g68_mirror_g51_1",
    "lib.all_work_offsets_taken",
    "lib.tool_taken_above_stock",
    "dogleg.limit",
    "lib.fanuc_haas_mazak_okuma",
    "lib.shank_flute_length_holder",
    "lib.feeds_speeds_not_checked",
    "lib.cycle_time_estimate",
    "lib.machine_travel_checked_only",
    "lib.threads_not_drawn_tap",
    "lib.stock_bottom_sides_below",
];

/// The texts of [`LIMITS`], for the report and the web page.
pub fn limits_text() -> Vec<&'static str> {
    LIMITS.iter().map(|id| t(id)).collect()
}

/// At most this many issues of one rule are listed; the counts have them all.
pub const LIST_MAX: usize = 50;

/// Keeps the first [`LIST_MAX`] issues of each rule and adds a note with the full count.
fn cap(issues: &Findings) -> Vec<Issue> {
    let (first, more) = issues.first(LIST_MAX);
    let mut out: Vec<Issue> = first.into_iter().cloned().collect();
    out.extend(more.into_iter().map(|(rule, n)| Issue {
        line: 0,
        severity: Severity::Note,
        rule,
        text: tr!(
            "lib.issues_rule_first_listed",
            count = n,
            list_max = LIST_MAX
        ),
    }));
    out
}

/// The sides where the model reaches out of the stock by more than `tol`. Only the columns of the
/// stock are compared, so a part that the stock cannot hold would pass without this.
fn outside_stock(m: &Model, s: &Stock, tol: f64) -> Option<String> {
    let mut out = Vec::new();
    for (k, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        for (sign, by) in [("-", s.min[k] - m.min[k]), ("+", m.max[k] - s.max[k])] {
            if by > tol {
                out.push(tr!("lib.side_by", axis = axis, sign = sign, by = f3(by)));
            }
        }
    }
    (!out.is_empty()).then(|| tr!("lib.model_outside_stock_check", sides = out.join(", ")))
}

/// Each tool of `Config::tools` is under its own number: the key is the number the program uses,
/// and every report names a tool by it, so a tool whose own number differs is refused (#54).
pub fn check_tool_keys(tools: &BTreeMap<u32, Tool>) -> Result<(), String> {
    match tools.iter().find(|(k, t)| **k != t.number) {
        Some((k, t)) => Err(tr!("lib.tools_list_tool_given", given = k, tool = t.number)),
        None => Ok(()),
    }
}

/// What the interpreter takes of `cfg`.
fn options(cfg: &Config, dialect: &Dialect) -> Result<Options, String> {
    let facts = cfg.facts_dir.as_ref();
    let known_codes = facts.map(|dir| dialect::known_codes(dir, dialect));
    Ok(Options {
        default_units: cfg.units,
        chord_mm: cfg.chord,
        known_codes: known_codes.transpose()?,
        assumed: cfg.assumed,
        tools: cfg.tools.clone(),
    })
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
    let opts = options(cfg, &dialect)?;
    let travel = cfg.travel.as_ref();
    let mut prog = interp::interpret_on(program, &dialect, &opts, limits::MAX_MOVES, travel);
    let stock = match &cfg.stock {
        StockSpec::Box(s) => *s,
        StockSpec::Size(s) => Stock {
            min: [-s[0] / 2.0, -s[1] / 2.0, -s[2]],
            max: [s[0] / 2.0, s[1] / 2.0, 0.0],
        },
        StockSpec::Model { xy, top } => {
            let m = model.ok_or(t("lib.stock_model_needs_model"))?;
            Stock {
                min: [m.min[0] - xy, m.min[1] - xy, m.min[2]],
                max: [m.max[0] + xy, m.max[1] + xy, m.max[2] + top],
            }
        }
    };
    let mut dexel = Dexel::new(&stock, cfg.resolution)?;
    let (summary, sim_issues) = sim::run_with_fixtures(&prog, &cfg.tools, fixtures, &mut dexel);
    let mut issues = std::mem::take(&mut prog.issues);
    issues.append(sim_issues);
    if let Some(text) = model.and_then(|m| outside_stock(m, &stock, cfg.tolerance)) {
        issues.push(Issue {
            line: 0,
            severity: Severity::Error,
            rule: "model-outside-stock",
            text,
        });
    }
    issues.sort();
    let deviation = model
        .map(|m| deviation::compare(&dexel, m, cfg.tolerance, &cfg.other_setup))
        .transpose()?;
    let errors = issues.count(Severity::Error);
    let warnings = issues.count(Severity::Warning);
    let issues = cap(&issues);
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
        bar: None,
        limits: limits_text(),
    };
    Ok(Outcome {
        report,
        dexel,
        deviation,
        program: prog,
    })
}
