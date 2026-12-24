//! The core for 2D cutting programs (plasma, laser, waterjet, wire EDM): reads where the head cuts, takes
//! the kerf out of the sheet and gives the parts, the skeleton and what is wrong with the cuts
//! (#24). One control is one table in `codes.rs`; the first is the Tormach plasma table.
//! Provenance: our own code; control facts from ncfacts (manual and page in codes.rs).

pub mod checks;
pub mod codes;
pub mod comp;
pub mod cuts;
pub mod field;
pub mod geom;
pub mod join;
pub mod outline;
pub mod pieces;
pub mod read;
pub mod ring;
pub mod script;
pub mod svg;
pub mod wire;

use std::collections::BTreeMap;

use gcode_sim::catalog::{f1, f2, f3, t, tr};
use gcode_sim::issue::{Issue, Severity, Units};
use serde::Serialize;

use crate::codes::{Process, Table};
use crate::cuts::Cut;
use crate::field::{Field, Sheet};
use crate::geom::P;
use crate::join::Join;
use crate::pieces::{Kind, Piece};

/// What the run needs besides the program.
#[derive(Debug, Clone)]
pub struct Config {
    pub control: String,
    /// The sheet (mm). Without it, a sheet round the cuts is taken.
    pub sheet: Option<Sheet>,
    /// The thickness of the sheet (mm).
    pub thickness: f64,
    /// The kerf width (mm); it wins over the program's tool comments.
    pub kerf: Option<f64>,
    /// The distance between the points of the grid (mm); without it, a tenth of the kerf, or more
    /// when that is too fine.
    pub resolution: Option<f64>,
    /// The program's path is the middle of the kerf already.
    pub offset_path: bool,
    /// What only a wire EDM program needs.
    pub wire: wire::Options,
}

/// One cut, for the report.
#[derive(Debug, Clone, Serialize)]
pub struct CutReport {
    pub number: usize,
    /// The lines where the cutting goes on and off.
    pub lines: [usize; 2],
    pub pierce_mm: Option<P>,
    pub length_mm: f64,
    pub kerf_mm: f64,
    /// G41 or G42 is on in it.
    pub kerf_offset: bool,
    /// It parts at least one piece from the rest.
    pub parts_a_piece: bool,
    /// The pierce and height values that the program sets.
    pub values: BTreeMap<&'static str, f64>,
    /// The control looks the other values up in its own table.
    pub values_from_table: bool,
}

/// The JSON report.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub tool: &'static str,
    pub version: &'static str,
    pub program: String,
    pub control: String,
    pub process: &'static str,
    /// The manual pages behind the control's rules.
    pub control_sources: Vec<String>,
    pub units: Option<Units>,
    pub sheet_mm: Sheet,
    pub thickness_mm: f64,
    pub resolution_mm: f64,
    pub cuts: Vec<CutReport>,
    pub cut_length_mm: f64,
    /// The area that the kerf takes away (mm2).
    pub kerf_area_mm2: f64,
    pub pieces: Vec<Piece>,
    pub errors: usize,
    pub warnings: usize,
    pub issues: Vec<Issue>,
    /// No error.
    pub pass: bool,
    pub limits: Vec<&'static str>,
}

/// What the run gives back.
#[derive(Debug)]
pub struct Outcome {
    pub report: Report,
    pub cuts: Vec<Cut>,
}

/// What the run does not model (also in the decision file).
pub const LIMITS: &[&str] = &[
    "sheet.lib.kerf_slot_width_upright",
    "sheet.lib.straight_edges_arcs_placed",
    "sheet.lib.piece_part_scrap_comes",
    "sheet.lib.feeds_power_gas_heights",
    "sheet.lib.all_work_offsets_taken",
];

/// The report lists at most this many issues of one rule; the counts have them all.
const LIST_MAX: usize = 50;
/// Most cuts of a program.
const MAX_CUTS: usize = 100_000;
/// Most points of all the paths together.
const MAX_POINTS: usize = 4_000_000;

/// The box round the cuts with room for the kerf.
fn sheet_round(cuts: &[Cut]) -> Option<Sheet> {
    let mut s = Sheet {
        min: [f64::MAX; 2],
        max: [f64::MIN; 2],
    };
    let mut wide: f64 = 0.0;
    for c in cuts {
        wide = wide.max(c.kerf);
        for p in &c.pts {
            for (k, v) in p.iter().enumerate() {
                s.min[k] = s.min[k].min(*v);
                s.max[k] = s.max[k].max(*v);
            }
        }
    }
    let m = 5.0 + 2.0 * wide;
    (s.min[0] <= s.max[0]).then(|| Sheet {
        min: s.min.map(|v| v - m),
        max: s.max.map(|v| v + m),
    })
}

/// The grid with the cuts in it: at the given resolution, else at the finest of three that fits.
fn grid(
    sheet: Sheet,
    cuts: &[Cut],
    thin: f64,
    res: Option<f64>,
    wired: Option<&wire::Wired>,
) -> Result<Field, String> {
    let tries = res.map_or(vec![thin / 10.0, thin / 6.0, thin / 4.0], |r| vec![r]);
    let mut why = String::new();
    for cell in tries {
        let made = Field::new(sheet, cell).and_then(|mut f| {
            if let Some(w) = wired {
                wire::stops::cut(&mut f, cuts, w, thin * thin)?;
                return Ok(f);
            }
            for (k, c) in cuts.iter().enumerate() {
                f.cut(k as u32, c)?;
            }
            Ok(f)
        });
        match made {
            Ok(f) => return Ok(f),
            Err(e) => why = e,
        }
    }
    Err(why)
}

fn above_zero(name: &str, v: f64) -> Result<(), String> {
    if v.is_finite() && v > 0.0 {
        return Ok(());
    }
    Err(tr!("sheet.lib.must_above", name = name))
}

fn cap(issues: Vec<Issue>) -> Vec<Issue> {
    let mut seen: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for i in issues {
        let n = seen.entry(i.rule).or_default();
        *n += 1;
        if *n <= LIST_MAX {
            out.push(i);
        }
    }
    for (rule, n) in seen.into_iter().filter(|(_, n)| *n > LIST_MAX) {
        out.push(Issue {
            line: 0,
            severity: Severity::Note,
            rule,
            text: tr!(
                "sheet.lib.issues_rule_first_listed",
                count = n,
                list_max = LIST_MAX
            ),
        });
    }
    out
}

/// Reads the program and cuts the sheet. An error here is one of the options or the size; what is
/// wrong with the program is in the report.
pub fn run(program: &str, name: &str, cfg: &Config) -> Result<Outcome, String> {
    gcode_sim::limits::check_program(program)?;
    above_zero(t("sheet.lib.thickness"), cfg.thickness)?;
    if let Some(k) = cfg.kerf {
        above_zero(t("sheet.lib.kerf"), k)?;
    }
    if let Some(r) = cfg.resolution {
        above_zero(t("sheet.lib.resolution"), r)?;
    }
    let table = Table::by_name(&cfg.control)?;
    let codes = wire::codes::Codes::by_name(table.name);
    let (read, wired) = match codes {
        Some(w) => {
            let rule = table.arc_radius_rule;
            let (read, wired) = wire::read::read(program, w, rule, &cfg.wire, cfg.kerf);
            (read, Some(wired))
        }
        None if !cfg.wire.is_empty() => return Err(wire::not_a_wire(table.name)),
        None => (read::read(program, &table, cfg.kerf), None),
    };
    let mut issues = read.issues;
    let (paths, bad) = comp::apply(&read.items);
    let fits = bad.is_empty();
    issues.extend(bad.into_iter().map(|(line, text)| Issue {
        line,
        severity: Severity::Error,
        rule: "kerf-offset",
        text,
    }));
    let cuts = cuts::cuts(&read.items, &paths, &mut issues);
    drop(paths);
    if cuts.len() > MAX_CUTS || cuts.iter().map(|c| c.pts.len()).sum::<usize>() > MAX_POINTS {
        return Err(tr!(
            "sheet.lib.program_more_cuts_more",
            max_cuts = MAX_CUTS,
            max_points = MAX_POINTS
        ));
    }
    if cuts.iter().all(|c| c.pts.len() < 2) {
        issues.push(Issue {
            line: 0,
            severity: Severity::Error,
            rule: "no-cut",
            text: t("sheet.lib.program_cuts_nothing").into(),
        });
    }
    let sheet = match cfg.sheet {
        Some(s) => s,
        None => {
            let s = sheet_round(&cuts).unwrap_or(Sheet {
                min: [0.0; 2],
                max: [10.0; 2],
            });
            let text = tr!(
                "sheet.lib.no_sheet_given_taken",
                x_min = f1(s.min[0]),
                x_max = f1(s.max[0]),
                y_min = f1(s.min[1]),
                y_max = f1(s.max[1])
            );
            issues.push(Issue {
                line: 0,
                severity: Severity::Note,
                rule: "sheet-assumed",
                text,
            });
            s
        }
    };
    let thin = cuts
        .iter()
        .map(|c| c.kerf)
        .filter(|k| *k > 0.0)
        .min_by(f64::total_cmp)
        .unwrap_or(1.0);
    if cfg.resolution.is_some_and(|r| r > thin / 3.0) {
        return Err(tr!(
            "sheet.lib.resolution_must_most_third",
            thin = f3(thin / 3.0)
        ));
    }
    let field = grid(sheet, &cuts, thin, cfg.resolution, wired.as_ref())?;
    let mut join = Join::new(&field);
    // Smaller than a square of one kerf: dust between cuts, not a piece.
    let dust = thin * thin;
    let (mut pieces, slivers) = pieces::pieces(&field, &mut join, dust);
    if slivers > 0 {
        issues.push(Issue {
            line: 0,
            severity: Severity::Note,
            rule: "slivers",
            text: tr!(
                "sheet.lib.pieces_smaller_mm2_left",
                slivers = slivers,
                dust = f2(dust)
            ),
        });
    }
    let seen = wired.as_ref().map(|w| {
        wire::sort::sort(&field, &mut join, &mut pieces, &cuts, w);
        let loose = wire::look::loose_at(&field, &mut join, &pieces);
        let loose: Vec<_> = loose.iter().map(|m| m.map(|m| m.stop)).collect();
        let seen = wire::look::look(&field, &mut join, &pieces, &cuts, w);
        (seen, loose)
    });
    let beside = checks::look(&field, &mut join, &pieces, &cuts);
    let points = (dust / (field.step[0] * field.step[1])).max(1.0) as u32;
    let roots: Vec<u32> = pieces.iter().map(|p| p.root).collect();
    let parts: Vec<u32> = pieces
        .iter()
        .filter(|p| p.kind == Kind::Part)
        .map(|p| p.root)
        .collect();
    let mut effects = join.undo(&field, &cuts, &roots, &parts, points);
    if wired.is_some() {
        wire::closing::settle(&mut effects, &cuts, field.cell(), points);
    }
    for (k, e) in effects.iter().enumerate() {
        for p in pieces.iter_mut().filter(|p| p.kind != Kind::Sheet) {
            if e.frees.contains(&p.root) {
                p.freed_by_cut = Some(k + 1);
            }
        }
    }
    issues.extend(match (&wired, &seen) {
        (Some(wired), Some((seen, loose_at))) => {
            let case = wire::check::Case {
                cuts: &cuts,
                wired,
                seen,
                effects: &effects,
                pieces: &pieces,
                loose_at,
                fresh: &field.marks.fresh,
                sheet: &sheet,
                sheet_given: cfg.sheet.is_some(),
                offset_path: cfg.offset_path,
                fits,
            };
            wire::check::check(&field, &case)
        }
        _ => checks::check(&cuts, &beside, &effects, &sheet, cfg.offset_path),
    });
    issues.sort_by_key(|i| (i.severity, i.line));
    let count = |s| issues.iter().filter(|i| i.severity == s).count();
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let whole = (sheet.max[0] - sheet.min[0]) * (sheet.max[1] - sheet.min[1]);
    let left: f64 = pieces.iter().map(|p| p.area_mm2).sum();
    let list = cuts
        .iter()
        .zip(&effects)
        .enumerate()
        .map(|(k, (c, e))| CutReport {
            number: k + 1,
            lines: c.lines,
            pierce_mm: c.pts.first().copied(),
            length_mm: c.length(),
            kerf_mm: c.kerf,
            kerf_offset: c.offset(),
            parts_a_piece: e.parts,
            values: c.values.set.clone(),
            values_from_table: c.values.from_table,
        })
        .collect();
    let limits = match table.process {
        Process::Wire => wire::LIMITS,
        _ => LIMITS,
    };
    let report = Report {
        tool: "sheet-sim",
        version: env!("CARGO_PKG_VERSION"),
        program: name.to_string(),
        control: table.name.to_string(),
        process: table.process.name(),
        control_sources: table.sources,
        units: read.units,
        sheet_mm: sheet,
        thickness_mm: cfg.thickness,
        resolution_mm: field.cell(),
        cuts: list,
        cut_length_mm: cuts.iter().map(Cut::length).sum(),
        kerf_area_mm2: whole - left,
        pieces,
        errors,
        warnings,
        issues: cap(issues),
        pass: errors == 0,
        limits: limits.iter().map(|id| t(id)).collect(),
    };
    Ok(Outcome { report, cuts })
}
