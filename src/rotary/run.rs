//! The whole run of an indexed program on a bar (#13): read, turn and cut, compare, report. The
//! report is the 3-axis one with a `bar` part. Provenance: our own code.

use std::collections::BTreeMap;

use serde::Serialize;

use super::before::{self, BeforeReport};
use super::height::{Known, Rooms};
use super::turner::Turner;
use super::views::Views;
use super::{Bar, Round, Setup, Side, compare, mesh};
use crate::catalog::{f3, t, tr};
use crate::dexel::Dexel;
use crate::dialect::Dialect;
use crate::fixture::Fixture;
use crate::found::Findings;
use crate::interp::{self, Options, Program};
use crate::issue::Severity;
use crate::length_carry::Others;
use crate::mesh::Mesh;
use crate::model::Model;
use crate::moves::Moves;
use crate::sim::RunSummary;
use crate::tools::Tool;
use crate::travel::Travel;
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
    /// The program of that line, when it is one of `before`.
    pub least_turn_room_program: Option<String>,
    /// The programs that cut the bar before this one, in order (#208). `chuck_hits`, `tailstock_hits`,
    /// the turns and the least room are of all the programs.
    pub before: Vec<BeforeReport>,
    /// The X where the part is sawn off the bar later, and the X between which the model was compared;
    /// `None` without a model.
    pub cut_off_x_mm: Vec<f64>,
    pub compared_x_mm: Option<[f64; 2]>,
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

/// What the programs on one bar are run with.
struct Job<'a> {
    dialect: &'a Dialect,
    opts: &'a Options,
    travel: Option<&'a Travel>,
    tools: &'a BTreeMap<u32, Tool>,
    fixtures: &'a [Fixture],
}

/// One program that was run.
struct Ran {
    prog: Program,
    summary: RunSummary,
    issues: Findings,
    /// The lines that hit the chuck and the tailstock.
    hits: [usize; 2],
    rooms: Rooms,
    ends_at_a0: bool,
}

impl Job<'_> {
    /// Cuts the bar as it is in `views`, with the map of A0 in `dexel`; afterwards every map is in the
    /// views.
    fn run(
        &self,
        (text, others): (&str, &Others),
        views: Views,
        dexel: &mut Dexel,
        from_a0: bool,
    ) -> (Ran, Views) {
        let mut prog = interp::interpret_bar(text, self.dialect, self.opts, self.travel, others);
        let facts = Known::new(&prog, self.dialect, self.travel);
        let mut turner = Turner::new(views, &prog, facts);
        turner.from_a0 = from_a0;
        let mut goes_on = |_| true;
        let watch = Watch::new(MAX_WORK, &mut goes_on);
        let (summary, found) = sim::run_turned(
            (&prog, &Moves::Kept(&prog.moves)),
            self.tools,
            self.fixtures,
            dexel,
            Some(&mut turner),
            watch,
            None,
        );
        let ends_at_a0 = turner.ends_at_a0();
        let (turns, mut views, hits, rooms) = turner.finish();
        views.leave(dexel);
        let mut issues = std::mem::take(&mut prog.issues);
        issues.append(found);
        issues.append(turns);
        let ran = Ran {
            prog,
            summary,
            issues,
            hits,
            rooms,
            ends_at_a0,
        };
        (ran, views)
    }
}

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
    run_indexed_after(&[], (program, name), model, cfg, fixtures, setup)
}

/// [`run_indexed`] on what the programs `before` (their names and texts, in order) leave of the bar
/// (#208). An error in one of them fails the run, because the bar is then not the one shown.
pub fn run_indexed_after(
    before: &[(String, String)],
    (program, name): (&str, &str),
    model: Option<&Model>,
    cfg: &Config,
    fixtures: &[Fixture],
    setup: &Setup,
) -> Result<Indexed, String> {
    limits::check_program(program)?;
    before::check(before, name)?;
    cfg.assumed.check()?;
    crate::check_tool_keys(&cfg.tools)?;
    setup.check()?;
    if model.is_none() && !setup.cut_off.is_empty() {
        return Err(t("rotary.run.cut_off_needs_model").into());
    }
    let dialect = Dialect::by_name(&cfg.control)?;
    let (side, source) = setup.side(&dialect)?;
    let tools = with_nose(&cfg.tools, setup.nose)?;
    let opts = crate::options(cfg, &dialect)?;
    let job = Job {
        dialect: &dialect,
        opts: &opts,
        travel: cfg.travel.as_ref(),
        tools: &tools,
        fixtures,
    };

    let (mut views, mut dexel) = Views::new(setup, side.sign(), cfg.resolution)?;
    let stock = views.box_mm();
    let (mut issues, mut plunges) = (Findings::default(), Vec::new());
    let (mut hits, mut rooms, mut nearest) = ([0, 0], Rooms::default(), None);
    let mut shared = before::Shared::default();
    let (mut from_a0, mut done) = (true, Vec::new());
    let mut add = |ran: &Ran, name: &str, last: bool| {
        hits = [0, 1].map(|k: usize| hits[k] + ran.hits[k]);
        rooms.turns += ran.rooms.turns;
        rooms.not_judged += ran.rooms.not_judged;
        shared.add(name, &ran.prog, &ran.summary);
        if let Some(c) = ran.rooms.closest
            && rooms.closest.is_none_or(|old| c.0 < old.0)
        {
            rooms.closest = Some(c);
            nearest = (!last).then(|| name.to_string());
        }
    };
    let mut later = before::take_lengths(before, (program, name), &dialect, &opts);
    let mut others = Others::default();
    for (k, (name, text)) in before.iter().enumerate() {
        others.later = later.pop().flatten();
        let (mut ran, back) = job.run((text, &others), views, &mut dexel, from_a0);
        others.after(&mut ran.prog, name);
        views = back;
        before::mark_lines(&mut views, k);
        dexel = views.restart();
        from_a0 = ran.ends_at_a0;
        add(&ran, name, false);
        let tail = tr!("rotary.run.in_program", program = name);
        ran.issues.mark(&tail);
        ran.summary.plunges.iter_mut().for_each(|p| p.mark(&tail));
        plunges.extend(ran.summary.plunges.iter().cloned());
        done.push(BeforeReport {
            program: name.clone(),
            errors: ran.issues.count(Severity::Error),
            warnings: ran.issues.count(Severity::Warning),
            turns: ran.rooms.turns,
            turns_not_judged: ran.rooms.not_judged,
            run: ran.summary,
        });
        issues.append(ran.issues);
    }
    let (ran, mut views) = job.run((program, &others), views, &mut dexel, from_a0);
    add(&ran, name, true);
    let (prog, mut summary) = (ran.prog, ran.summary);
    issues.append(ran.issues);
    summary.plunges.extend(plunges);

    said(&mut issues, setup, side, &source);
    let offsets = shared.settle(&tools, &mut issues);
    let keep = model.map(|m| {
        let by = compare::outside_bar(&views, m);
        if by > cfg.tolerance {
            let text = tr!("rotary.run.model_outside", by = f3(by));
            issues.add("model-outside-stock", Severity::Error, 0, text);
        }
        let (keep, through, idle) = compare::kept(setup, m, cfg.tolerance);
        if let Some(x) = idle {
            let text = tr!("rotary.run.cut_off_idle", x = x);
            issues.add("cut-off-one-side", Severity::Warning, 0, text);
        }
        for x in through {
            let text = tr!("rotary.run.cut_off_through", x = x);
            issues.add("cut-off-in-part", Severity::Error, 0, text);
        }
        if keep != setup.ends {
            let text = tr!("rotary.run.compared", from = keep[0], to = keep[1]);
            issues.add("cut-off", Severity::Note, 0, text);
        }
        keep
    });
    let (tol, regions) = (cfg.tolerance, &cfg.other_setup);
    let compared = model
        .zip(keep)
        .map(|(m, keep)| compare::compare(&views, m, tol, regions, keep))
        .transpose()?;
    let (mut deviation, seen) = compared.unzip();
    if let Some(d) = &mut deviation {
        before::name_lines(d, before);
    }
    let fits = model.zip(keep);
    let fits = fits.filter(|_| deviation.as_ref().is_some_and(|d| d.pass));
    let both_ways = fits
        .map(|(m, keep)| compare::other_way_passes(&mut views, m, tol, regions, keep))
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
        work_offsets: offsets.into_iter().collect(),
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
            chuck_hits: hits[0],
            tailstock_hits: hits[1],
            turns: rooms.turns,
            turns_not_judged: rooms.not_judged,
            least_turn_room_mm: rooms.closest.map(|c| c.0),
            least_turn_room_line: rooms.closest.map(|c| c.1),
            least_turn_room_program: nearest,
            before: done,
            cut_off_x_mm: setup.cut_off.clone(),
            compared_x_mm: keep,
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
