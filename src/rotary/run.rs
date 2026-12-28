//! The whole run of an indexed program on a bar (#13): read, turn and cut, compare, report. The
//! report is the 3-axis one with a `bar` part. Provenance: our own code.

use std::collections::BTreeMap;

use serde::Serialize;

use super::height::Known;
use super::turner::Turner;
use super::views::Views;
use super::{Bar, Round, Setup, Side, compare, mesh};
use crate::catalog::{f3, t, tr};
use crate::deviation::Deviation;
use crate::dialect::Dialect;
use crate::fixture::Fixture;
use crate::found::Findings;
use crate::interp::{self, Program};
use crate::issue::Severity;
use crate::mesh::Mesh;
use crate::model::Model;
use crate::moves::Moves;
use crate::tools::Tool;
use crate::work::{MAX_WORK, Watch};
use crate::{Config, LIMITS, Report, limits, sim};

/// What the JSON report says of the bar.
#[derive(Debug, Clone, Serialize)]
pub struct BarReport {
    pub bar: Bar,
    /// The X of its two ends (mm).
    pub ends_x_mm: [f64; 2],
    /// The Y and Z of the line that A turns about (mm).
    pub a_line_yz_mm: [f64; 2],
    /// The side that is on top at A90, and who says so.
    pub a90_top: Side,
    pub a90_top_source: String,
    pub chuck: Option<Round>,
    pub tailstock: Option<Round>,
    pub spindle_nose_mm: Option<f64>,
    pub through_mm: f64,
    /// Program lines where a part of a tool goes into the chuck or the tailstock.
    pub chuck_hits: usize,
    pub tailstock_hits: usize,
    /// The turns of A, and at how many of them the room was not judged: each is a warning
    /// (`a-turn-not-judged`). At every other one it was.
    pub turns: usize,
    pub turns_not_judged: usize,
    /// The least room between the tool and what a turn of A sweeps (mm, below 0: inside), and its line.
    pub least_turn_room_mm: Option<f64>,
    pub least_turn_room_line: Option<usize>,
    /// The part passes the comparison also when A turns the other way, so the model does not show
    /// which way is right (`a-direction-not-proven`). `None`: no model, or the part does not pass.
    pub model_fits_both_ways: Option<bool>,
    /// The comparison from each angle; empty without a model.
    pub views: Vec<ViewReport>,
}

/// The comparison with the model as it is seen at one angle.
#[derive(Debug, Clone, Serialize)]
pub struct ViewReport {
    pub a_deg: f64,
    /// The program cuts at this angle.
    pub cut: bool,
    pub max_overcut_mm: f64,
    pub max_undercut_mm: f64,
    pub max_stock_left_uncut_mm: f64,
    pub pass: bool,
}

/// What [`run_indexed`] gives back.
pub struct Indexed {
    pub report: Report,
    pub program: Program,
    views: Views,
}

impl Indexed {
    /// The cut bar at A0, as a closed mesh. It takes a second or so, so it is made only when asked for.
    pub fn part(&self) -> Mesh {
        mesh::part(&self.views)
    }
}

/// The limits of the 3-axis run that are not so with a bar.
const NOT_HERE: &[&str] = &[
    "lib.axes_vertical_tool_material",
    "lib.all_work_offsets_taken",
    "lib.stock_bottom_sides_below",
];

/// The limits that only a bar has.
const HERE: &[&str] = &[
    "rotary.run.axes",
    "rotary.run.walls",
    "rotary.run.ends",
    "rotary.run.heights",
    "rotary.run.turning",
    "rotary.run.round_chuck",
];

/// Runs `program` on the bar of `setup` and, when a model is given (at A0), compares the result with
/// it. `cfg.stock` is not used: the bar is the stock.
pub fn run_indexed(
    program: &str,
    name: &str,
    model: Option<&Model>,
    cfg: &Config,
    fixtures: &[Fixture],
    setup: &Setup,
) -> Result<Indexed, String> {
    limits::check_program(program)?;
    cfg.assumed.check()?;
    crate::check_tool_keys(&cfg.tools)?;
    setup.check()?;
    let dialect = Dialect::by_name(&cfg.control)?;
    let (side, source) = setup.side(&dialect)?;
    let tools = with_nose(&cfg.tools, setup.nose)?;
    let opts = crate::options(cfg, &dialect)?;
    let mut prog = interp::interpret_bar(program, &dialect, &opts, cfg.travel.as_ref());

    let (views, mut dexel) = Views::new(setup, side.sign(), cfg.resolution)?;
    let stock = views.box_mm();
    let facts = Known::new(&prog, &dialect, cfg.travel.as_ref());
    let mut turner = Turner::new(views, &prog, facts);
    let mut goes_on = |_| true;
    let watch = Watch::new(MAX_WORK, &mut goes_on);
    let (summary, found) = sim::run_turned(
        (&prog, &Moves::Kept(&prog.moves)),
        &tools,
        fixtures,
        &mut dexel,
        Some(&mut turner),
        watch,
    );
    let (turns, mut views, [chuck_hits, tailstock_hits], rooms) = turner.finish();
    views.leave(&mut dexel);

    let mut issues = std::mem::take(&mut prog.issues);
    issues.append(found);
    issues.append(turns);
    said(&mut issues, setup, side, &source);
    if prog.work_offsets.len() > 1 {
        let all: Vec<&str> = prog.work_offsets.iter().map(String::as_str).collect();
        let text = tr!("rotary.run.offsets", offsets = all.join(", "));
        issues.add("a-work-offsets", Severity::Error, 0, text);
    }
    if let Some(m) = model {
        let by = compare::outside_bar(&views, m);
        if by > cfg.tolerance {
            let text = tr!("rotary.run.model_outside", by = f3(by));
            issues.add("model-outside-stock", Severity::Error, 0, text);
        }
    }
    let compared = model
        .map(|m| compare::compare(&views, m, cfg.tolerance, &cfg.other_setup))
        .transpose()?;
    let (deviation, seen): (Option<Deviation>, _) = compared.unzip();
    let fits = model.filter(|_| deviation.as_ref().is_some_and(|d| d.pass));
    let both_ways = fits
        .map(|m| compare::other_way_passes(&mut views, m, cfg.tolerance, &cfg.other_setup))
        .transpose()?;
    if both_ways == Some(true) {
        let text = t("rotary.run.fits_both_ways").into();
        issues.add("a-direction-not-proven", Severity::Note, 0, text);
    }
    issues.sort();
    let (errors, warnings) = (
        issues.count(Severity::Error),
        issues.count(Severity::Warning),
    );
    let limits = LIMITS.iter().filter(|id| !NOT_HERE.contains(id));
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
        issues: crate::found::listed(&issues, &summary.plunges),
        run: summary,
        errors,
        warnings,
        model_box_mm: model.map(|m| [m.min, m.max]),
        pass: errors == 0 && deviation.as_ref().is_none_or(|d| d.pass),
        deviation,
        rebuild: None,
        time: None,
        bar: Some(BarReport {
            bar: setup.bar,
            ends_x_mm: setup.ends,
            a_line_yz_mm: setup.line,
            a90_top: side,
            a90_top_source: source,
            chuck: setup.chuck,
            tailstock: setup.tailstock,
            spindle_nose_mm: setup.nose,
            through_mm: setup.through,
            chuck_hits,
            tailstock_hits,
            turns: rooms.turns,
            turns_not_judged: rooms.not_judged,
            least_turn_room_mm: rooms.closest.map(|c| c.0),
            least_turn_room_line: rooms.closest.map(|c| c.1),
            model_fits_both_ways: both_ways,
            views: seen.unwrap_or_default(),
        }),
        limits: HERE.iter().chain(limits).map(|id| t(id)).collect(),
    };
    Ok(Indexed {
        report,
        program: prog,
        views,
    })
}

/// The tools with the spindle nose above their holders.
fn with_nose(
    tools: &BTreeMap<u32, Tool>,
    nose: Option<f64>,
) -> Result<BTreeMap<u32, Tool>, String> {
    let mut tools = tools.clone();
    if nose.is_some() {
        let mut held = tools.values().filter(|t| !t.body.holder.is_empty());
        if held.next().is_none() {
            return Err(t("rotary.run.nose_needs_holder").into());
        }
        tools.values_mut().for_each(|t| t.body.nose = nose);
    }
    Ok(tools)
}

/// What the user must read before a first run: which way A turns, and what was not checked.
fn said(issues: &mut Findings, setup: &Setup, side: Side, source: &str) {
    let side = match side {
        Side::Front => t("rotary.run.front"),
        Side::Back => t("rotary.run.back"),
    };
    let text = tr!("rotary.run.direction", side = side, source = source);
    issues.add("a-direction", Severity::Note, 0, text);
    if setup.chuck.is_none() {
        let text = t("rotary.run.no_chuck").into();
        issues.add("chuck-not-checked", Severity::Warning, 0, text);
    }
    if setup.nose.is_none() {
        let text = t("rotary.run.no_nose").into();
        issues.add("spindle-nose-not-checked", Severity::Note, 0, text);
    }
}
