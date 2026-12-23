//! job-card: one picture and one page for a G-code program, or for a folder of them. It runs
//! gcode-sim and measures the part that is left. Provenance: our own code.

mod card;
mod measure;
mod passes;
mod picture;
mod png;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::dexel::{Dexel, Stock};
use gcode_sim::dialect::{Control, Dialect};
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::{Issue, Severity, Units};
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
--jobs also writes index.md. Exit 0: the pages are written (read them); 2: usage or input.";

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
    s.trim().parse().map_err(|_| format!("bad number `{s}`"))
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
fn parse(args: &[String], base: &Path) -> Result<Args, String> {
    let mut a = Args {
        out: PathBuf::from("."),
        ..Args::default()
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut val = || it.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--control" => a.job.control = val()?.clone(),
            "--also" => a.job.also.push(val()?.clone()),
            "--stock" => a.job.stock = Some(stock(val()?)?),
            "--tools" => a.job.tools = Some(base.join(val()?)),
            "--model" => a.job.model = Some(base.join(val()?)),
            "--tol" => a.job.tol = Some(number(val()?)?),
            "--res" => a.job.res = Some(number(val()?)?),
            "--title" => a.job.title = Some(val()?.clone()),
            "--drill-angle" => a.job.assumed.drill = Some(tools::angle(arg, number(val()?)?)?),
            "--spot-angle" => a.job.assumed.spot = Some(tools::angle(arg, number(val()?)?)?),
            "--units" => {
                a.job.units = Some(match val()?.as_str() {
                    "mm" => Units::Mm,
                    "inch" | "in" => Units::Inch,
                    u => return Err(format!("unit `{u}`: use mm or inch")),
                });
            }
            "--jobs" => a.jobs = Some(PathBuf::from(val()?)),
            "--facts" => a.facts = Some(PathBuf::from(val()?)),
            "--out" => a.out = PathBuf::from(val()?),
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => a.job.program = base.join(s),
        }
    }
    Ok(a)
}

/// A text file of at most `max` bytes (#39).
fn read(p: &Path, what: &str, max: usize) -> Result<String, String> {
    limits::read_text(p, what, max)
}

fn save(dir: &Path, file: &str, bytes: &[u8]) -> Result<(), String> {
    let p = dir.join(file);
    std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))
}

fn png(d: &Dexel, paint: Option<&dyn Fn(usize) -> [u8; 3]>) -> Vec<u8> {
    png::encode(picture::width(), &picture::draw(d, paint))
}

fn make(job: &Job, facts: Option<&PathBuf>, out: &Path) -> Result<Card, String> {
    if job.control.is_empty() {
        return Err(format!("{}: --control is required", job.program.display()));
    }
    let text = read(&job.program, "the program", limits::MAX_PROGRAM_BYTES)?;
    // Before the program is split into words, as `gcode_sim::run` checks it.
    limits::check_lines(&text).map_err(|e| format!("{}: {e}", job.program.display()))?;
    let part = |p: Option<&std::ffi::OsStr>| p.and_then(|s| s.to_str()).unwrap_or("job").to_owned();
    let (name, stem) = (part(job.program.file_name()), part(job.program.file_stem()));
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
        save(
            out,
            &format!("{stem}.deviation.png"),
            &png(&run.dexel, Some(&paint)),
        )?;
    }
    let mut d = run.dexel;
    let offcuts = measure::drop_offcuts(&mut d);
    save(out, &format!("{stem}.png"), &png(&d, None))?;
    save(
        out,
        &format!("{stem}.part.stl"),
        &write::stl(&mesh::part(&d, 0.001)),
    )?;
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
        title: job.title.clone().unwrap_or_else(|| stem.replace('-', " ")),
        guessed_stock: job.stock.is_none(),
        // SINUMERIK has no G43 and H: T and D give the length.
        length_words: match dialect.control {
            Control::Sinumerik => Vec::new(),
            c => passes::length_words(&text, c),
        },
        regions: measure::regions(&d),
        outline: measure::outline(&d),
        part_volume: measure::volume(&d),
        stem,
        report: run.report,
        tools,
        passes,
        offcuts,
        others,
    };
    save(out, &format!("{}.md", card.stem), card.page().as_bytes())?;
    println!(
        "{}: {} errors, {} warnings, {} passes that cut nothing, {} tool length questions",
        card.report.program,
        card.report.errors,
        card.report.warnings,
        card.passes.air.len(),
        card.length_words.len()
    );
    if let Some(v) = card::verdict(&card.report) {
        println!("  model: {v}");
    }
    Ok(card)
}

fn go(args: &[String]) -> Result<(), String> {
    let a = parse(args, Path::new(""))?;
    std::fs::create_dir_all(&a.out).map_err(|e| format!("{}: {e}", a.out.display()))?;
    let Some(list) = &a.jobs else {
        return make(&a.job, a.facts.as_ref(), &a.out).map(|_| ());
    };
    let base = list.parent().unwrap_or(Path::new(""));
    let mut cards = Vec::new();
    for line in read(list, "the job list", limits::MAX_TABLE_BYTES)?.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<String> = line.split_whitespace().map(String::from).collect();
        let job = parse(&words, base)?.job;
        cards.push(make(&job, a.facts.as_ref(), &a.out)?);
    }
    save(&a.out, "index.md", card::index(&cards).as_bytes())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match go(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("job-card: {e}");
            }
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
