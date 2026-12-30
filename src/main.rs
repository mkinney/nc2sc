//! gcode-sim command line: simulate one program, write the machined part, the deviation colour
//! map and the JSON report. Provenance: our own code.

#[path = "main/bar.rs"]
mod bar;
#[path = "main/brief.rs"]
mod brief;
#[path = "main/probe.rs"]
mod probe;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::catalog::{from_command_line, set_language, t, tr};
use gcode_sim::cycle_time::{self, Machine};
use gcode_sim::deviation::Region;
use gcode_sim::dexel::Stock;
use gcode_sim::fixture::Fixture;
use gcode_sim::interp::Program;
use gcode_sim::issue::Units;
use gcode_sim::moves::Moves;
use gcode_sim::outputs::Outputs;
use gcode_sim::rotary::{Setup, run_indexed_after};
use gcode_sim::shown::{complain, print, shown};
use gcode_sim::tools::AssumedAngles;
use gcode_sim::travel::Travel;
use gcode_sim::{Config, Report, StockSpec, limits, mesh, model, operations};
use gcode_sim::{rebuild, tools, write};

const USAGE: &str = "main.usage";

struct Args {
    program: PathBuf,
    /// The programs that cut the bar before it, in order (#208).
    before: Vec<PathBuf>,
    cfg: Config,
    tools: Option<PathBuf>,
    model: Option<PathBuf>,
    model_scale: f64,
    model_offset: [f64; 3],
    out: PathBuf,
    brief: bool,
    probes: Vec<[f64; 2]>,
    fixtures: Vec<Fixture>,
    rebuild: bool,
    time: bool,
    machine: Machine,
    /// A bar in a rotary axis, instead of the stock.
    setup: Option<Setup>,
}

fn nums(s: &str) -> Result<Vec<f64>, String> {
    s.split(',')
        .map(|v| {
            v.trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| tr!("main.bad_number_in", number = v, given = s))
        })
        .collect()
}

fn units(s: &str) -> Result<Units, String> {
    match s {
        "mm" => Ok(Units::Mm),
        "inch" | "in" => Ok(Units::Inch),
        _ => Err(tr!("main.unit_use_inch", given = s)),
    }
}

fn stock(s: &str) -> Result<StockSpec, String> {
    if let Some(rest) = s.strip_prefix("model") {
        let m = if rest.is_empty() {
            vec![0.0, 0.0]
        } else {
            nums(rest.trim_start_matches(','))?
        };
        return match m[..] {
            [xy, top] => Ok(StockSpec::Model { xy, top }),
            _ => Err(t("main.stock_model_takes_two").into()),
        };
    }
    match nums(s)?[..] {
        [x, y, z] => Ok(StockSpec::Size([x, y, z])),
        [a, b, c, d, e, f] => Ok(StockSpec::Box(Stock {
            min: [a, b, c],
            max: [d, e, f],
        })),
        _ => Err(t("main.stock_takes_numbers_size").into()),
    }
}

/// The path after the option `arg`: any name that the system takes, also one that is not UTF-8.
fn path(arg: &str, given: Option<&OsString>) -> Result<PathBuf, String> {
    given
        .map(PathBuf::from)
        .ok_or_else(|| tr!("main.needs_value", arg = arg))
}

fn parse(args: &[OsString]) -> Result<Args, String> {
    let mut program = None;
    let (mut control, mut stock_spec) = (None, None);
    let (mut travel, mut offsets, mut lengths) = (None, Vec::new(), Vec::new());
    let mut a = Args {
        program: PathBuf::new(),
        before: Vec::new(),
        cfg: Config {
            control: String::new(),
            stock: StockSpec::Size([0.0; 3]),
            resolution: 0.1,
            tools: BTreeMap::new(),
            units: None,
            facts_dir: None,
            tolerance: 0.05,
            chord: 0.002,
            other_setup: Vec::new(),
            assumed: AssumedAngles::default(),
            travel: None,
        },
        tools: None,
        model: None,
        model_scale: 1.0,
        model_offset: [0.0; 3],
        out: PathBuf::from("."),
        brief: false,
        probes: Vec::new(),
        fixtures: Vec::new(),
        rebuild: false,
        time: false,
        machine: Machine::default(),
        setup: None,
    };
    let mut bar = bar::Given::default();
    let mut it = args.iter();
    while let Some(given) = it.next() {
        let arg = &*given.to_string_lossy();
        let mut val = || {
            let v = it.next().ok_or(tr!("main.needs_value", arg = arg))?;
            let text = v.to_str().map(String::from);
            text.ok_or_else(|| tr!("main.not_text", arg = arg, given = v.to_string_lossy()))
        };
        let num = |v: String| {
            let read = v.parse::<f64>().ok().filter(|v| v.is_finite());
            read.ok_or_else(|| tr!("main.option_bad_number", arg = arg, number = v))
        };
        match arg {
            "--control" => control = Some(val()?),
            "--stock" => stock_spec = Some(stock(&val()?)?),
            "--tools" => a.tools = Some(path(arg, it.next())?),
            "--model" => a.model = Some(path(arg, it.next())?),
            "--model-units" => a.model_scale = units(&val()?)?.scale(),
            "--model-offset" => match nums(&val()?)?[..] {
                [x, y, z] => a.model_offset = [x, y, z],
                _ => return Err(t("main.model_offset_takes").into()),
            },
            "--drill-angle" => a.cfg.assumed.drill = Some(tools::angle(arg, num(val()?)?)?),
            "--spot-angle" => a.cfg.assumed.spot = Some(tools::angle(arg, num(val()?)?)?),
            "--travel" => travel = Some(val()?),
            "--work-offset" => offsets.push(val()?),
            "--tool-length" => lengths.push(val()?),
            "--tol" => a.cfg.tolerance = num(val()?)?,
            "--res" => a.cfg.resolution = num(val()?)?,
            "--chord" => a.cfg.chord = num(val()?)?,
            "--units" => a.cfg.units = Some(units(&val()?)?),
            "--facts" => a.cfg.facts_dir = Some(path(arg, it.next())?),
            "--out" => a.out = path(arg, it.next())?,
            "--format" => {
                a.brief = match val()?.as_str() {
                    "brief" => true,
                    "json" => false,
                    f => return Err(tr!("main.format_use_json_brief", given = f)),
                }
            }
            "--probe" => match nums(&val()?)?[..] {
                [x, y] => a.probes.push([x, y]),
                _ => return Err(t("main.probe_takes").into()),
            },
            "--other-setup" => match nums(&val()?)?[..] {
                [x0, y0, x1, y1] => {
                    let r = Region::new([x0, y0], [x1, y1]);
                    a.cfg
                        .other_setup
                        .push(r.map_err(|e| format!("{arg}: {e}"))?);
                }
                _ => return Err(t("main.other_setup_takes_xmin").into()),
            },
            "--fixture" => match nums(&val()?)?[..] {
                [x0, y0, z0, x1, y1, z1] => {
                    let f = Fixture::new([x0, y0, z0], [x1, y1, z1]);
                    a.fixtures.push(f.map_err(|e| format!("{arg}: {e}"))?);
                }
                _ => return Err(t("main.fixture_takes_xmin_ymin").into()),
            },
            "--rebuild" => a.rebuild = true,
            "--time" => a.time = true,
            "--rapid" => (a.machine.set_rapid(&val()?)).map_err(|e| format!("{arg}: {e}"))?,
            "--tool-change" => {
                let s = num(val()?)?;
                (a.machine.set_tool_change(s)).map_err(|e| format!("{arg}: {e}"))?;
            }
            // Taken before the options are read, so that their errors are in the language too.
            "--lang" => drop(val()?),
            "-h" | "--help" => return Err(String::new()),
            "--before" => a.before.push(path(arg, it.next())?),
            s if bar::Given::knows(s) => bar.set(s, &val()?)?,
            s if s.starts_with("--") => return Err(tr!("main.unknown_option", given = s)),
            _ if program.is_none() => program = Some(PathBuf::from(given)),
            s => return Err(tr!("main.program_time_not_also", given = s)),
        }
    }
    a.program = program.ok_or(t("main.no_program_given"))?;
    a.cfg.control = control.ok_or(t("main.control_required"))?;
    let other = [
        (stock_spec.is_some(), "--stock"),
        (a.rebuild, "--rebuild"),
        (!a.probes.is_empty(), "--probe"),
    ];
    a.setup = bar.setup(other.iter().find(|o| o.0).map(|o| o.1))?;
    if a.setup.is_none() {
        if !a.before.is_empty() {
            return Err(tr!("main_bar.needs_bar", arg = "--before"));
        }
        a.cfg.stock = stock_spec.ok_or(t("main.stock_required"))?;
    }
    a.cfg.travel = Travel::parse(travel.as_deref(), &offsets, &lengths)?;
    if !(a.cfg.tolerance > 0.0 && a.cfg.chord > 0.0) {
        return Err(t("main.tol_chord_must_above").into());
    }
    Ok(a)
}

fn load_model(a: &Args) -> Result<Option<model::Model>, String> {
    let Some(path) = &a.model else {
        return Ok(None);
    };
    let bytes = limits::read(path, t("main.model"), limits::MAX_MODEL_BYTES)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut m = if matches!(ext.as_str(), "step" | "stp") {
        let deflection = model::step_deflection(a.cfg.tolerance);
        model::read_step(&String::from_utf8_lossy(&bytes), deflection)?
    } else {
        model::read_stl(&bytes)?
    };
    m.place(a.model_scale, a.model_offset);
    Ok(Some(m))
}

/// Every file that a run can write, by what follows the program's name; the report is written last.
const SUFFIXES: &[&str] = &[
    ".part.stl",
    ".part.3mf",
    ".deviation.ply",
    ".deviation.3mf",
    ".solidcraft.json",
    ".report.json",
];

fn add_part(files: &mut Outputs, part: &mesh::Mesh) -> Result<(), String> {
    files.add(".part.stl", &write::stl(part))?;
    files.add(".part.3mf", &write::three_mf(part)?)
}

/// The time, the report and what is printed.
fn finish(
    mut files: Outputs,
    a: &Args,
    text: &str,
    (program, moves): (&Program, &Moves),
    mut r: Report,
    probes: &[String],
) -> Result<bool, String> {
    let (ops, _) = operations::operations_in(text, program, moves, usize::MAX);
    r.time = Some(cycle_time::cycle_time_in(
        (program, moves),
        &r.run.met,
        &ops,
        &a.machine,
        r.errors,
    ));
    let json = serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?;
    files.add(".report.json", json.as_bytes())?;
    files.finish()?;
    probes.iter().for_each(|p| complain(p));
    if a.brief {
        print(&brief::text(&r, a.time))?;
    } else {
        print(&format!("{json}\n"))?;
    }
    Ok(brief::passes(&r))
}

fn go(mut a: Args) -> Result<bool, String> {
    let file = a.program.file_name().unwrap_or(a.program.as_os_str());
    let name = shown(&file.to_string_lossy());
    let stem = Path::new(file).file_stem().unwrap_or(file);
    let inputs = [Some(&a.program), a.tools.as_ref(), a.model.as_ref()];
    let inputs = inputs.into_iter().flatten().chain(&a.before);
    let inputs: Vec<&Path> = inputs.map(PathBuf::as_path).collect();
    let mut files = Outputs::begin(&a.out, stem, SUFFIXES, &inputs)?;
    let text = limits::read_text(&a.program, t("main.program"), limits::MAX_PROGRAM_BYTES)?;
    if let Some(p) = &a.tools {
        let table = limits::read_text(p, t("main.tool_table"), limits::MAX_TABLE_BYTES)?;
        a.cfg.tools = tools::parse_table(&table)?;
    }
    let model = load_model(&a)?;
    if let Some(setup) = &a.setup {
        let (before, last) = (bar::read_before(&a.before)?, (&*text, &*name));
        let out = run_indexed_after(&before, last, model.as_ref(), &a.cfg, &a.fixtures, setup)?;
        add_part(&mut files, &out.part())?;
        let moves = Moves::Kept(&out.program.moves);
        return finish(files, &a, &text, (&out.program, &moves), out.report, &[]);
    }
    // Only the rebuild goes back and forth in the moves; no other run keeps many (#19).
    let model = model.as_ref();
    let (mut out, again) = if a.rebuild {
        let out = gcode_sim::run_with_fixtures(&text, &name, model, &a.cfg, &a.fixtures)?;
        (out, None)
    } else {
        let run =
            gcode_sim::run_streamed(&text, &name, model, &a.cfg, &a.fixtures, limits::KEPT_MOVES)?;
        (run.0, Some(run.1))
    };
    add_part(&mut files, &mesh::part(&out.dexel, 0.001))?;
    if let Some(dev) = &out.deviation {
        let cells = out.dexel.nx * out.dexel.ny;
        let step = ((cells as f64 / 250_000.0).sqrt().ceil() as usize).max(1);
        let cmap = mesh::colour_map(&out.dexel, &dev.field, dev.tolerance_mm, step);
        files.add(".deviation.ply", &write::ply(&cmap))?;
        files.add(".deviation.3mf", &write::three_mf(&cmap)?)?;
    }
    if a.rebuild {
        let r = rebuild::rebuild(&out, &a.cfg)?;
        let script = serde_json::to_string_pretty(&rebuild::script::script(&out.report, &r))
            .map_err(|e| e.to_string())?;
        files.add(".solidcraft.json", script.as_bytes())?;
        out.report.rebuild = Some(r);
    }
    let probes: Vec<String> = a.probes.iter().map(|at| probe::probe(&out, at)).collect();
    let kept = Moves::Kept(&out.program.moves);
    let moves = again.as_ref().map_or(kept, Moves::Again);
    finish(
        files,
        &a,
        &text,
        (&out.program, &moves),
        out.report,
        &probes,
    )
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let words = args.iter().map(|a| a.to_string_lossy().into_owned());
    set_language(&from_command_line(&words.collect::<Vec<_>>()));
    // A message can quote the program, a table or a file name.
    let failed = |e: String| complain(&format!("gcode-sim: {}", shown(&e)));
    if args == ["--version"] {
        let version = tr!("main.version", version = env!("CARGO_PKG_VERSION"));
        return match print(&format!("{version}\n")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(2),
        };
    }
    let a = match parse(&args) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                failed(e);
            }
            complain(t(USAGE));
            return ExitCode::from(2);
        }
    };
    match go(a) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            failed(e);
            ExitCode::from(2)
        }
    }
}
