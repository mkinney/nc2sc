//! gcode-sim command line: simulate one program, write the machined part, the deviation colour
//! map and the JSON report. Provenance: our own code.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::cycle_time::{self, Machine};
use gcode_sim::deviation::Region;
use gcode_sim::dexel::Stock;
use gcode_sim::fixture::Fixture;
use gcode_sim::issue::Units;
use gcode_sim::tools::AssumedAngles;
use gcode_sim::travel::Travel;
use gcode_sim::{Config, StockSpec, cycle_time_text, limits, mesh, model, operations};
use gcode_sim::{rebuild, tools, write};

const USAGE: &str = "usage:
  gcode-sim <program.nc> --control <linuxcnc|tormach|fanuc|centroid|haas|grbl|grblhal|mach3|mach4|mazak|okuma|sinumerik>
            --stock <spec> [--tools <table>] [--model <part.stl|part.step>] [--model-units mm|inch]
            [--model-offset X,Y,Z] [--tol <mm>] [--res <mm>] [--units mm|inch]
            [--facts <ncfacts dir>] [--out <dir>] [--format json|brief] [--chord <mm>]
            [--probe X,Y]... [--other-setup xmin,ymin,xmax,ymax]...
            [--drill-angle <deg>] [--spot-angle <deg>] [--rebuild]
            [--travel <spec>] [--work-offset G54=X,Y[,Z]]... [--tool-length T1=<mm>]...
            [--fixture xmin,ymin,zmin,xmax,ymax,zmax]...
            [--time] [--rapid <mm/min>|X,Y,Z] [--tool-change <s>]

--stock: X,Y,Z (a size in mm, centred on X0 Y0, top at Z0), or xmin,ymin,zmin,xmax,ymax,zmax
(mm), or model[,XY,TOP] (the model's box grown by XY mm on each side and TOP mm on top).
--tools: one tool per line `<T> <flat|ball|bull|drill|chamfer|tap|threadmill> <diameter>
[r=<corner>] [angle=<deg>] [pitch=<pitch>|tpi=<n>] [flute=<length>] [shank=<diameter>]
[stickout=<length> holder=<diameter>x<length>,...]`, `units mm|inch` lines. flute, shank, stickout
and holder: report where they go into stock; tools not in the table come from CamCraft tool comments.
--drill-angle, --spot-angle: the point angle to assume for a drill or a spot drill (its comment
has the word `spot`) whose comment gives no angle, for example 118 and 90. Off unless given: such
a tool is then an error. Each tool cut with an assumed angle is a warning.
--travel: the machine's travel in mm: X,Y,Z (the length of each axis), or the lowest and highest
machine positions, xmin,ymin,zmin,xmax,ymax,zmax. A program that does not fit is an error.
--work-offset: the machine position (mm) of the program zero, so that each move is checked against
the limits; needs --travel with 6 numbers. On Okuma the name is G15 H1 to G15 H200. With a Z,
also give the --tool-length (the length offset, mm) of each tool; T0 is before the first tool
change. Without a Z, Z is checked by size.
--fixture: a box (mm, work coordinates), such as a vise jaw, that no part of a tool may go into.
--time: with --format brief, also print where the program spends its time. The JSON report always
has it (`time`). --rapid and --tool-change are your machine's; without them assumed numbers are used.
--other-setup: a rectangle (mm) whose uncut stock another setup removes; without it, stock over
the model that the program never cut fails the run.
A STEP model is meshed to within a tenth of --tol; an STL model is compared as it is.
--rebuild writes <out>/<name>.solidcraft.json, a SolidCraft command script of the cut part (flat
floors, walls, bores and drilled holes), and checks it against the simulation.
--probe prints the top of the column at X,Y (mm) and the line that last cut it, on stderr.
--tol and --res default to 0.05 mm and 0.1 mm. --units is the unit before G20/G21
(SINUMERIK: before G70, G71, G700 or G710).
Writes <out>/<name>.part.stl, .part.3mf, .deviation.ply, .deviation.3mf and .report.json.
Exit 0: no error and within tolerance (and the rebuilt model matches the cut); 1: not so; 2: usage.";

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
                .map_err(|_| format!("bad number `{v}` in `{s}`"))
        })
        .collect()
}

fn units(s: &str) -> Result<Units, String> {
    match s {
        "mm" => Ok(Units::Mm),
        "inch" | "in" => Ok(Units::Inch),
        _ => Err(format!("unit `{s}`: use mm or inch")),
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
            _ => Err("--stock model takes two margins: model,XY,TOP".into()),
        };
    }
    match nums(s)?[..] {
        [x, y, z] => Ok(StockSpec::Size([x, y, z])),
        [a, b, c, d, e, f] => Ok(StockSpec::Box(Stock {
            min: [a, b, c],
            max: [d, e, f],
        })),
        _ => Err("--stock takes 3 numbers (size) or 6 (min and max corners)".into()),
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
        let mut val = || it.next().cloned().ok_or(format!("{arg} needs a value"));
        let num = |v: String| {
            v.parse::<f64>()
                .map_err(|_| format!("{arg}: bad number `{v}`"))
        };
        match arg.as_str() {
            "--control" => control = Some(val()?),
            "--stock" => stock_spec = Some(stock(&val()?)?),
            "--tools" => {
                let p = PathBuf::from(val()?);
                let text = limits::read_text(&p, "the tool table", limits::MAX_TABLE_BYTES)?;
                a.cfg.tools = tools::parse_table(&text)?;
            }
            "--model" => a.model = Some(PathBuf::from(val()?)),
            "--model-units" => a.model_scale = units(&val()?)?.scale(),
            "--model-offset" => match nums(&val()?)?[..] {
                [x, y, z] => a.model_offset = [x, y, z],
                _ => return Err("--model-offset takes X,Y,Z".into()),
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
                _ => return Err("--probe takes X,Y (mm)".into()),
            },
            "--other-setup" => match nums(&val()?)?[..] {
                [x0, y0, x1, y1] => {
                    let r = Region::new([x0, y0], [x1, y1]);
                    a.cfg
                        .other_setup
                        .push(r.map_err(|e| format!("{arg}: {e}"))?);
                }
                _ => return Err("--other-setup takes xmin,ymin,xmax,ymax (mm)".into()),
            },
            "--fixture" => match nums(&val()?)?[..] {
                [x0, y0, z0, x1, y1, z1] => {
                    let f = Fixture::new([x0, y0, z0], [x1, y1, z1]);
                    a.fixtures.push(f.map_err(|e| format!("{arg}: {e}"))?);
                }
                _ => return Err("--fixture takes xmin,ymin,zmin,xmax,ymax,zmax (mm)".into()),
            },
            "--rebuild" => a.rebuild = true,
            "--time" => a.time = true,
            "--rapid" => (a.machine.set_rapid(&val()?)).map_err(|e| format!("{arg}: {e}"))?,
            "--tool-change" => {
                let s = num(val()?)?;
                (a.machine.set_tool_change(s)).map_err(|e| format!("{arg}: {e}"))?;
            }
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => program = Some(PathBuf::from(s)),
        }
    }
    a.program = program.ok_or("no program given")?;
    a.cfg.control = control.ok_or("--control is required")?;
    a.cfg.stock = stock_spec.ok_or("--stock is required")?;
    a.cfg.travel = Travel::parse(travel.as_deref(), &offsets, &lengths)?;
    if !(a.cfg.tolerance > 0.0 && a.cfg.chord > 0.0) {
        return Err("--tol and --chord must be above 0".into());
    }
    Ok(a)
}

fn load_model(a: &Args) -> Result<Option<model::Model>, String> {
    let Some(path) = &a.model else {
        return Ok(None);
    };
    let bytes = limits::read(path, "the model", limits::MAX_MODEL_BYTES)?;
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
        return "PASS".into();
    }
    let mut why = Vec::new();
    match r.errors {
        0 => {}
        1 => why.push("1 error".to_string()),
        n => why.push(format!("{n} errors")),
    }
    if r.deviation.as_ref().is_some_and(|d| !d.pass) {
        why.push("out of tolerance".into());
    }
    if r.rebuild.as_ref().is_some_and(|b| !b.matches) {
        why.push("the rebuilt model differs".into());
    }
    if why.is_empty() {
        "FAIL".into()
    } else {
        format!("FAIL ({})", why.join(", "))
    }
}

fn go(a: &Args) -> Result<bool, String> {
    let text = limits::read_text(&a.program, "the program", limits::MAX_PROGRAM_BYTES)?;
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
            eprintln!("probe X{x} Y{y}: outside the stock");
            continue;
        }
        let k = j as usize * d.nx + i as usize;
        let dev = out
            .deviation
            .as_ref()
            .and_then(|v| v.field.get(k))
            .map_or(String::new(), |v| format!(", deviation {v:.4} mm"));
        eprintln!(
            "probe X{x} Y{y}: top Z{:.4} mm, last cut by line {}{dev}",
            d.h[k], d.line[k]
        );
    }
    let r = &out.report;
    if a.brief {
        println!(
            "{}: {} errors, {} warnings, {} rapids into stock, {} feed plunges",
            r.program, r.errors, r.warnings, r.run.rapid_into_stock, r.run.feed_plunges
        );
        if let Some(d) = &r.deviation {
            println!(
                "deviation at tol {} mm, res {} mm: max over-cut {:.4} mm (line {}), max under-cut {:.4} mm (line {}), uncut stock left {:.4} mm ({} columns over tol, {} more given to another setup): {}",
                d.tolerance_mm,
                d.resolution_mm,
                d.max_overcut.amount_mm,
                d.max_overcut.line,
                d.max_undercut.amount_mm,
                d.max_undercut.line,
                d.max_stock_left_uncut.amount_mm,
                d.uncut_columns_over_tol,
                d.uncut_columns_excluded,
                if d.pass {
                    "within tolerance"
                } else {
                    "out of tolerance"
                }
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
            println!("  line {} {:?} {}: {}", i.line, i.severity, i.rule, i.text);
        }
        println!("verdict: {}", verdict(r));
    } else {
        println!("{json}");
    }
    Ok(passes(r))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = match parse(&args) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("gcode-sim: {e}");
            }
            eprintln!("{USAGE}");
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
