//! gcode-sim command line: simulate one program, write the machined part, the deviation colour
//! map and the JSON report. Provenance: our own code.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::catalog::{f4, from_command_line, names, set_language, t, tr};
use gcode_sim::cycle_time::{self, Machine};
use gcode_sim::deviation::Region;
use gcode_sim::dexel::Stock;
use gcode_sim::fixture::Fixture;
use gcode_sim::issue::Units;
use gcode_sim::tools::AssumedAngles;
use gcode_sim::travel::Travel;
use gcode_sim::{Config, StockSpec, cycle_time_text, limits, mesh, model, operations};
use gcode_sim::{rebuild, tools, write};

const USAGE: &str = "main.usage";

struct Args {
    program: PathBuf,
    cfg: Config,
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
}

fn nums(s: &str) -> Result<Vec<f64>, String> {
    s.split(',')
        .map(|v| {
            v.trim()
                .parse::<f64>()
                .map_err(|_| tr!("main.bad_number_in", number = v, given = s))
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

fn parse(args: &[String]) -> Result<Args, String> {
    let mut program = None;
    let (mut control, mut stock_spec) = (None, None);
    let (mut travel, mut offsets, mut lengths) = (None, Vec::new(), Vec::new());
    let mut a = Args {
        program: PathBuf::new(),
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
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut val = || it.next().cloned().ok_or(tr!("main.needs_value", arg = arg));
        let num = |v: String| {
            v.parse::<f64>()
                .map_err(|_| tr!("main.option_bad_number", arg = arg, number = v))
        };
        match arg.as_str() {
            "--control" => control = Some(val()?),
            "--stock" => stock_spec = Some(stock(&val()?)?),
            "--tools" => {
                let p = PathBuf::from(val()?);
                let text = limits::read_text(&p, t("main.tool_table"), limits::MAX_TABLE_BYTES)?;
                a.cfg.tools = tools::parse_table(&text)?;
            }
            "--model" => a.model = Some(PathBuf::from(val()?)),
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
            "--facts" => a.cfg.facts_dir = Some(PathBuf::from(val()?)),
            "--out" => a.out = PathBuf::from(val()?),
            "--format" => a.brief = val()? == "brief",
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
            s if s.starts_with("--") => return Err(tr!("main.unknown_option", given = s)),
            s => program = Some(PathBuf::from(s)),
        }
    }
    a.program = program.ok_or(t("main.no_program_given"))?;
    a.cfg.control = control.ok_or(t("main.control_required"))?;
    a.cfg.stock = stock_spec.ok_or(t("main.stock_required"))?;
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

fn save(dir: &Path, file: String, bytes: &[u8]) -> Result<(), String> {
    let p = dir.join(file);
    std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))
}

/// The whole run passes: the simulation, and the rebuilt model when one was asked for.
fn passes(r: &gcode_sim::Report) -> bool {
    r.pass && r.rebuild.as_ref().is_none_or(|b| b.matches)
}

/// The run's verdict for the brief output: PASS only when the whole run passes, else what failed
/// it (#43). With `--rebuild`, a model that is not the whole cut fails the run too (#75).
fn verdict(r: &gcode_sim::Report) -> String {
    if passes(r) {
        return t("main.pass").into();
    }
    let mut why = Vec::new();
    match r.errors {
        0 => {}
        1 => why.push(t("main.error").to_string()),
        n => why.push(tr!("main.errors", count = n)),
    }
    if r.deviation.as_ref().is_some_and(|d| !d.pass) {
        why.push(t("main.out_tolerance").into());
    }
    if r.rebuild.as_ref().is_some_and(|b| !b.matches) {
        why.push(t("main.rebuilt_model_differs").into());
    }
    if why.is_empty() {
        t("main.fail_only").into()
    } else {
        tr!("main.fail", why = why.join(", "))
    }
}

fn go(a: &Args) -> Result<bool, String> {
    let text = limits::read_text(&a.program, t("main.program"), limits::MAX_PROGRAM_BYTES)?;
    let name = a
        .program
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("program")
        .to_string();
    let stem = a
        .program
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("program")
        .to_string();
    let model = load_model(a)?;
    let mut out = gcode_sim::run_with_fixtures(&text, &name, model.as_ref(), &a.cfg, &a.fixtures)?;
    std::fs::create_dir_all(&a.out).map_err(|e| format!("{}: {e}", a.out.display()))?;
    let part = mesh::part(&out.dexel, 0.001);
    save(&a.out, format!("{stem}.part.stl"), &write::stl(&part))?;
    save(&a.out, format!("{stem}.part.3mf"), &write::three_mf(&part)?)?;
    if let Some(dev) = &out.deviation {
        let cells = out.dexel.nx * out.dexel.ny;
        let step = ((cells as f64 / 250_000.0).sqrt().ceil() as usize).max(1);
        let cmap = mesh::colour_map(&out.dexel, &dev.field, dev.tolerance_mm, step);
        save(&a.out, format!("{stem}.deviation.ply"), &write::ply(&cmap))?;
        save(
            &a.out,
            format!("{stem}.deviation.3mf"),
            &write::three_mf(&cmap)?,
        )?;
    }
    if a.rebuild {
        let r = rebuild::rebuild(&out, &a.cfg)?;
        let script = serde_json::to_string_pretty(&rebuild::script::script(&out.report, &r))
            .map_err(|e| e.to_string())?;
        save(&a.out, format!("{stem}.solidcraft.json"), script.as_bytes())?;
        out.report.rebuild = Some(r);
    }
    let (ops, _) = operations::operations(&text, &out.program, usize::MAX);
    let (met, errors) = (&out.report.run.met, out.report.errors);
    let time = cycle_time::cycle_time(&out.program, met, &ops, &a.machine, errors);
    out.report.time = Some(time);
    let json = serde_json::to_string_pretty(&out.report).map_err(|e| e.to_string())?;
    save(&a.out, format!("{stem}.report.json"), json.as_bytes())?;
    for [x, y] in &a.probes {
        let d = &out.dexel;
        let (i, j) = (((x - d.x0) / d.cell).floor(), ((y - d.y0) / d.cell).floor());
        if i < 0.0 || j < 0.0 || i as usize >= d.nx || j as usize >= d.ny {
            eprintln!("{}", tr!("main.probe_outside_stock", x = x, y = y));
            continue;
        }
        let k = j as usize * d.nx + i as usize;
        let dev = out
            .deviation
            .as_ref()
            .and_then(|v| v.field.get(k))
            .map_or(String::new(), |v| tr!("main.deviation", by = f4(v)));
        eprintln!(
            "{}",
            tr!(
                "main.probe_top_last_cut",
                x = x,
                y = y,
                z = f4(d.h[k]),
                line = d.line[k],
                deviation = dev
            )
        );
    }
    let r = &out.report;
    if a.brief {
        println!(
            "{}",
            tr!(
                "main.counts",
                program = r.program,
                errors = r.errors,
                warnings = r.warnings,
                rapid_into_stock = r.run.rapid_into_stock,
                feed_plunges = r.run.feed_plunges
            )
        );
        if let Some(d) = &r.deviation {
            println!(
                "{}",
                tr!(
                    "main.deviation_line",
                    tolerance_mm = d.tolerance_mm,
                    resolution_mm = d.resolution_mm,
                    over = f4(d.max_overcut.amount_mm),
                    over_line = d.max_overcut.line,
                    under = f4(d.max_undercut.amount_mm),
                    under_line = d.max_undercut.line,
                    left = f4(d.max_stock_left_uncut.amount_mm),
                    uncut_columns_over_tol = d.uncut_columns_over_tol,
                    uncut_columns_excluded = d.uncut_columns_excluded,
                    result = if d.pass {
                        t("main.within_tolerance")
                    } else {
                        t("main.out_tolerance")
                    }
                )
            );
        }
        if let Some(b) = &r.rebuild {
            println!("{}", b.brief());
        }
        if let Some(t) = r.time.as_ref().filter(|_| a.time) {
            print!("{}", cycle_time_text::text(t));
        }
        // An assumed angle is never cut (#54): it comes first, then the first 20 other findings.
        let (assumed, rest): (Vec<_>, Vec<_>) =
            r.issues.iter().partition(|i| i.rule == "assumed-angle");
        for i in assumed.into_iter().chain(rest.into_iter().take(20)) {
            println!(
                "{}",
                tr!(
                    "main.issue_line",
                    line = i.line,
                    severity = names::severity(i.severity),
                    rule = i.rule,
                    text = i.text
                )
            );
        }
        println!("{}", tr!("main.verdict", verdict = verdict(r)));
    } else {
        println!("{json}");
    }
    Ok(passes(r))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    set_language(&from_command_line(&args));
    if args == ["--version"] {
        println!(
            "{}",
            tr!("main.version", version = env!("CARGO_PKG_VERSION"))
        );
        return ExitCode::SUCCESS;
    }
    let a = match parse(&args) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("gcode-sim: {e}");
            }
            eprintln!("{}", t(USAGE));
            return ExitCode::from(2);
        }
    };
    match go(&a) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("gcode-sim: {e}");
            ExitCode::from(2)
        }
    }
}
