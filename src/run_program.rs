//! A run: the program is read, cuts the stock, and the part is compared with the model.
//! Provenance: our own code.

use crate::catalog::{f3, t, tr};
use crate::cycle_time::{Machine, Table};
use crate::dexel::{Dexel, Stock};
use crate::dialect::{self, Dialect};
use crate::fixture::Fixture;
use crate::interp::{self, Move, Options, Program};
use crate::issue::{Issue, Severity};
use crate::model::Model;
use crate::moves::{Again, Moves};
use crate::operations::Splitter;
use crate::sim::Met;
use crate::work::{MAX_WORK, Watch};
use crate::{Config, Outcome, Report, StockSpec, check_tool_keys, limits_text};
use crate::{deviation, found, limits, sim};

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

/// What the interpreter takes of `cfg`.
pub(crate) fn options(cfg: &Config, dialect: &Dialect) -> Result<Options, String> {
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
    let prog = interp::interpret_on(program, &dialect, &opts, limits::MAX_MOVES, travel);
    cut(prog, None, (name, &dialect), model, cfg, fixtures)
}

/// [`run_with_fixtures`] for a long program (#19): with more than `keep` moves
/// ([`limits::KEPT_MOVES`] on the command line) the interpreter hands each move to the simulation as it
/// makes it. `Outcome::program` has no moves: what needs them after the run reads them from the
/// [`Again`]. The report and the stock are the same, and the report has the time on `machine`, which is
/// made in the walk of the cut (#221).
pub fn run_streamed<'a>(
    program: &'a str,
    name: &str,
    model: Option<&Model>,
    cfg: &Config,
    fixtures: &[Fixture],
    (keep, machine): (usize, &Machine),
) -> Result<(Outcome, Again<'a>), String> {
    limits::check_program(program)?;
    cfg.assumed.check()?;
    check_tool_keys(&cfg.tools)?;
    let dialect = Dialect::by_name(&cfg.control)?;
    let opts = options(cfg, &dialect)?;
    let travel = cfg.travel.as_ref();
    let (prog, again) = Again::survey(program, &dialect, &opts, limits::MAX_MOVES, travel, keep);
    let walk = Some((program, &again, machine));
    let out = cut(prog, walk, (name, &dialect), model, cfg, fixtures)?;
    Ok((out, again))
}

/// Cuts the stock with the program. Its moves are its own list, or they are made again from its text, and
/// the operations and the time are made with the cut then.
fn cut(
    mut prog: Program,
    walk: Option<(&str, &Again, &Machine)>,
    (name, dialect): (&str, &Dialect),
    model: Option<&Model>,
    cfg: &Config,
    fixtures: &[Fixture],
) -> Result<Outcome, String> {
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
    let mut issues = std::mem::take(&mut prog.issues);
    let moves = walk.map_or(Moves::Kept(&prog.moves), |w| Moves::Again(w.1));
    let mut goes_on = |_| true;
    let watch = Watch::new(MAX_WORK, &mut goes_on);
    let mut timed = walk.map(|(text, _, machine)| {
        let split = Splitter::new(text, &prog, usize::MAX);
        (split, Table::new(&prog, &moves, machine))
    });
    let mut see = |i: usize, m: &Move, met: Met| match &mut timed {
        Some((split, table)) => {
            split.see(i, m);
            table.see(split.ops(), (i, m), met);
            true
        }
        None => false,
    };
    let after: Option<sim::After> = walk.is_some().then_some(&mut see);
    let (tools, dex) = (&cfg.tools, &mut dexel);
    let (summary, sim_issues) = sim::run_moves(&prog, &moves, tools, fixtures, dex, watch, after);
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
    let issues = found::listed(&issues, &summary.plunges);
    let time = timed.map(|(split, table)| table.finish(&split.finish().0, errors));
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
        time,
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
