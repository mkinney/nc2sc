//! job-card: one picture and one page for a G-code program, or for a folder of them. It runs
//! gcode-sim and measures the part that is left. Provenance: our own code.

mod card;
mod measure;
mod names;
mod passes;
mod picture;
mod png;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::{Control, Dialect};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::{Issue, Severity, Units};
use gcode_sim::outputs::Outputs;
use gcode_sim::shown::{complain, print, shown};
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, StockSpec, limits, mesh, model, tools, write};

use crate::card::Card;

const USAGE: &str = "usage:
  job-card <program.nc> --control <name> [--stock <spec>] [--tools <table>] [--units mm|inch]
           [--also <control>]... [--model <part.stl>] [--tol <mm>] [--res <mm>]
           [--facts <dir>] [--title <text>] [--out <dir>]
           [--drill-angle <deg>] [--spot-angle <deg>]
  job-card --jobs <list> [--facts <dir>] [--out <dir>]

--stock: X,Y,Z in mm (centred on X0 Y0, top at Z0) or xmin,ymin,zmin,xmax,ymax,zmax.
Without it the stock is guessed from the tool paths, and the page says so.
--drill-angle, --spot-angle: the point angle to assume for a drill or a spot drill whose comment
gives none (off unless given; each such tool is then a warning).
--also: the findings that another control gives and --control does not.
--jobs: a text file with one program and its options on each line, paths from the file's folder.
Writes <name>.png, <name>.md and <name>.part.stl (and <name>.deviation.png with --model);
--jobs also writes index.md. The files of an earlier run with these names are removed first; an
output is never written over an input. A name with other characters than A-Z a-z 0-9 . _ - gets a
number, and so does the second program of a list with the same name. Exit 0: the pages are written (read them); 2: usage or input.";

#[derive(Default)]
struct Job {
    program: PathBuf,
    control: String,
    also: Vec<String>,
    stock: Option<Stock>,
    tools: Option<PathBuf>,
    units: Option<Units>,
    model: Option<PathBuf>,
    tol: Option<f64>,
    res: Option<f64>,
    title: Option<String>,
    assumed: AssumedAngles,
}

#[derive(Default)]
struct Args {
    job: Job,
    jobs: Option<PathBuf>,
    facts: Option<PathBuf>,
    out: PathBuf,
}

fn number(s: &str) -> Result<f64, String> {
    let v = s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    v.ok_or_else(|| format!("bad number `{s}`"))
}

fn stock(s: &str) -> Result<Stock, String> {
    let v: Vec<f64> = s.split(',').map(number).collect::<Result<_, _>>()?;
    match v[..] {
        [x, y, z] => Ok(Stock {
            min: [-x / 2.0, -y / 2.0, -z],
            max: [x / 2.0, y / 2.0, 0.0],
        }),
        [a, b, c, d, e, f] => Ok(Stock {
            min: [a, b, c],
            max: [d, e, f],
        }),
        _ => Err("--stock takes 3 or 6 numbers".into()),
    }
}

/// Reads options; the paths of a job start at `base`.
fn parse(args: &[OsString], base: &Path) -> Result<Args, String> {
    let mut a = Args {
        out: PathBuf::from("."),
        ..Args::default()
    };
    let mut program = None;
    let mut it = args.iter();
    while let Some(given) = it.next() {
        let arg = &*given.to_string_lossy();
        let mut path = || it.next().ok_or(format!("{arg} needs a value"));
        let text = |v: &OsString| {
            let text = v.to_str().map(String::from);
            text.ok_or_else(|| format!("{arg}: `{}` is not UTF-8 text", v.to_string_lossy()))
        };
        match arg {
            "--tools" => a.job.tools = Some(base.join(path()?)),
            "--model" => a.job.model = Some(base.join(path()?)),
            "--jobs" => a.jobs = Some(PathBuf::from(path()?)),
            "--facts" => a.facts = Some(PathBuf::from(path()?)),
            "--out" => a.out = PathBuf::from(path()?),
            "--control" => a.job.control = text(path()?)?,
            "--also" => a.job.also.push(text(path()?)?),
            "--stock" => a.job.stock = Some(stock(&text(path()?)?)?),
            "--tol" => a.job.tol = Some(number(&text(path()?)?)?),
            "--res" => a.job.res = Some(number(&text(path()?)?)?),
            "--title" => a.job.title = Some(text(path()?)?),
            "--drill-angle" => {
                a.job.assumed.drill = Some(tools::angle(arg, number(&text(path()?)?)?)?);
            }
            "--spot-angle" => {
                a.job.assumed.spot = Some(tools::angle(arg, number(&text(path()?)?)?)?);
            }
            "--units" => {
                a.job.units = Some(match text(path()?)?.as_str() {
                    "mm" => Units::Mm,
                    "inch" | "in" => Units::Inch,
                    u => return Err(format!("unit `{u}`: use mm or inch")),
                });
            }
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ if program.is_none() => program = Some(base.join(given)),
            s => {
                return Err(format!(
                    "one program at a time, not also `{s}` (see --jobs)"
                ));
            }
        }
    }
    match (program, &a.jobs) {
        (Some(_), Some(_)) => return Err("give a program or --jobs, not both".into()),
        (None, None) => return Err("no program given".into()),
        (p, _) => a.job.program = p.unwrap_or_default(),
    }
    Ok(a)
}

/// A text file of at most `max` bytes (#39).
fn read(p: &Path, what: &str, max: usize) -> Result<String, String> {
    limits::read_text(p, what, max)
}

/// Every file that a job can write, by what follows its name; the page is written last.
const SUFFIXES: &[&str] = &[".deviation.png", ".png", ".part.stl", ".md"];

/// The files that `job` reads.
fn inputs(job: &Job) -> impl Iterator<Item = &Path> {
    let all = [Some(&job.program), job.tools.as_ref(), job.model.as_ref()];
    all.into_iter().flatten().map(PathBuf::as_path)
}

fn stem(job: &Job) -> &OsStr {
    job.program.file_stem().unwrap_or(OsStr::new("job"))
}

fn png(d: &Dexel, paint: Option<&dyn Fn(usize) -> [u8; 3]>) -> Vec<u8> {
    png::encode(picture::width(), &picture::draw(d, paint))
}

/// The page of one job, under the name `slug`.
fn make(
    job: &Job,
    facts: Option<&PathBuf>,
    slug: String,
    mut files: Outputs,
) -> Result<Card, String> {
    if job.control.is_empty() {
        return Err(format!("{}: --control is required", job.program.display()));
    }
    let text = read(&job.program, "the program", limits::MAX_PROGRAM_BYTES)?;
    // Before the program is split into words, as `gcode_sim::run` checks it.
    limits::check_lines(&text).map_err(|e| format!("{}: {e}", job.program.display()))?;
    let name = job.program.file_name().unwrap_or(stem(job));
    let name = shown(&name.to_string_lossy());
    let table = match &job.tools {
        Some(p) => tools::parse_table(&read(p, "the tool table", limits::MAX_TABLE_BYTES)?)?,
        None => Default::default(),
    };
    let opts = Options {
        default_units: job.units,
        chord_mm: 0.002,
        known_codes: None,
        assumed: job.assumed,
        tools: table.clone(),
    };
    let dialect = Dialect::by_name(&job.control)?;
    let prog = interpret(&text, &dialect, &opts);
    let tools = passes::tools(&prog, &table);
    let stock = match job.stock {
        Some(s) => s,
        None => passes::guess_stock(&prog, &tools)
            .ok_or_else(|| format!("{name}: no cut found to guess the stock from; give --stock"))?,
    };
    let model = match &job.model {
        Some(p) => {
            let bytes = limits::read(p, "the model", limits::MAX_MODEL_BYTES)?;
            Some(model::read_stl(&bytes)?)
        }
        None => None,
    };
    let mut cfg = Config {
        control: job.control.clone(),
        stock: StockSpec::Box(stock),
        resolution: job.res.unwrap_or(0.1),
        tools: table,
        units: job.units,
        facts_dir: facts.cloned(),
        tolerance: job.tol.unwrap_or(0.05),
        chord: 0.002,
        other_setup: Vec::new(),
        travel: None,
        assumed: job.assumed,
    };
    let run = gcode_sim::run(&text, &name, model.as_ref(), &cfg)?;
    let mut again = Dexel::new(&stock, cfg.resolution)?;
    let passes = passes::passes(&prog, &tools, &mut again);
    if let Some(dev) = &run.deviation {
        let paint = |c: usize| mesh::colour(dev.field[c], dev.tolerance_mm);
        files.add(".deviation.png", &png(&run.dexel, Some(&paint)))?;
    }
    let mut d = run.dexel;
    let offcuts = measure::drop_offcuts(&mut d);
    files.add(".png", &png(&d, None))?;
    files.add(".part.stl", &write::stl(&mesh::part(&d, 0.001)))?;
    let key = |i: &Issue| (i.line, i.rule);
    let here: BTreeSet<_> = run.report.issues.iter().map(key).collect();
    let mut others = Vec::new();
    for c in &job.also {
        cfg.control = c.clone();
        let r = gcode_sim::run(&text, &name, None, &cfg)?.report;
        let new = |i: &Issue| i.severity != Severity::Note && !here.contains(&key(i));
        others.push((c.clone(), r.issues.into_iter().filter(new).collect()));
    }
    let card = Card {
        title: match &job.title {
            Some(title) => title.clone(),
            None => stem(job).to_string_lossy().replace('-', " "),
        },
        guessed_stock: job.stock.is_none(),
        // SINUMERIK has no G43 and H: T and D give the length.
        length_words: match dialect.control {
            Control::Sinumerik => Vec::new(),
            c => passes::length_words(&text, c),
        },
        regions: measure::regions(&d),
        outline: measure::outline(&d),
        part_volume: measure::volume(&d),
        stem: slug,
        report: run.report,
        tools,
        passes,
        offcuts,
        others,
    };
    files.add(".md", card.page().as_bytes())?;
    files.finish()?;
    let mut said = format!(
        "{}: {} errors, {} warnings, {} passes that cut nothing, {} tool length questions\n",
        card.report.program,
        card.report.errors,
        card.report.warnings,
        card.passes.air.len(),
        card.length_words.len()
    );
    if let Some(v) = card::verdict(&card.report) {
        said += &format!("  model: {v}\n");
    }
    print(&said)?;
    Ok(card)
}

fn go(args: &[OsString]) -> Result<(), String> {
    let a = parse(args, Path::new(""))?;
    let Some(list) = &a.jobs else {
        let slug = names::slug(stem(&a.job));
        let read: Vec<&Path> = inputs(&a.job).collect();
        let files = Outputs::begin(&a.out, OsStr::new(&slug), SUFFIXES, &read)?;
        return make(&a.job, a.facts.as_ref(), slug, files).map(|_| ());
    };
    let base = list.parent().unwrap_or(Path::new(""));
    let mut jobs = Vec::new();
    for line in read(list, "the job list", limits::MAX_TABLE_BYTES)?.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<OsString> = line.split_whitespace().map(OsString::from).collect();
        jobs.push(parse(&words, base)?.job);
    }
    // No output of any job is an input of another one, and when a job fails, the pages of the jobs
    // after it are not those of an earlier run.
    let mut all: Vec<&Path> = jobs.iter().flat_map(inputs).collect();
    all.push(list);
    let mut index = Outputs::begin(&a.out, OsStr::new(names::INDEX), &[".md"], &all)?;
    let slugs = names::apart(&jobs.iter().map(stem).collect::<Vec<_>>());
    let begin = |s: &String| Outputs::begin(&a.out, OsStr::new(s), SUFFIXES, &all);
    let files = slugs.iter().map(begin).collect::<Result<Vec<_>, _>>()?;
    let mut cards = Vec::new();
    for ((job, slug), files) in jobs.iter().zip(slugs).zip(files) {
        cards.push(make(job, a.facts.as_ref(), slug, files)?);
    }
    index.add(".md", card::index(&cards).as_bytes())?;
    index.finish()
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match go(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !e.is_empty() {
                complain(&format!("job-card: {}", shown(&e)));
            }
            complain(USAGE);
            ExitCode::from(2)
        }
    }
}
