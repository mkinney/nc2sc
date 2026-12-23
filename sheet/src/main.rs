//! sheet-sim command line: reads one 2D cutting program and writes the SolidCraft script, a
//! picture and the JSON report. Provenance: our own code.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::limits;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::process::{ProcessOptions, code_pair};
use nc2sc_sheet::{Config, Report, script, svg};

const USAGE: &str = "usage:
  sheet-sim <program.nc> --control <name> --thickness <mm> [--kerf <mm>]
            [--sheet xmin,ymin,xmax,ymax] [--offset-path] [--res <mm>] [--out <dir>]
            [--tabs <mm>] [--cut-power <S>] [--water <on>,<off>] [--abrasive <on>,<off>]
            [--format json|brief]

--control: tormach-plasma, grbl-laser or waterjet-iso.
--thickness: the thickness of the sheet (mm); its top is at Z0.
--kerf: the kerf width (mm). Without it, from the tool comment (T1 ... - KERF 1.5).
--sheet: the sheet's corners (mm, the program's coordinates). Without it, a margin round the cuts.
--offset-path: the CAM moved the path by half a kerf already, so a program with no G41 or G42 is
right as it is.
--tabs: the widest tab (mm) that the cuts leave on purpose. A cut that stops before its own path
with a wider gap is an error up to five kerfs, and an open cut (a warning) past them.
--cut-power: grbl-laser: a lower S marks the sheet, it does not cut through.
--water, --abrasive: waterjet-iso: the M codes, such as M10,M11. --water is needed; leave
--abrasive out for a job with water only.
--res: the step of the grid (mm), at most a third of the kerf. Without it, a tenth of the kerf.
Writes <out>/<name>.solidcraft.json, .svg and .sheet.json.
Exit 0: no error; 1: an error in the program; 2: usage.";

struct Args {
    program: PathBuf,
    cfg: Config,
    out: PathBuf,
    brief: bool,
}

fn num(name: &str, v: &str) -> Result<f64, String> {
    v.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or(format!("{name}: bad number `{v}`"))
}

fn parse(args: &[String]) -> Result<Args, String> {
    let (mut program, mut control, mut thickness) = (None, None, None);
    let mut a = Args {
        program: PathBuf::new(),
        cfg: Config {
            control: String::new(),
            sheet: None,
            thickness: 0.0,
            kerf: None,
            resolution: None,
            offset_path: false,
            process: ProcessOptions::default(),
        },
        out: PathBuf::from("."),
        brief: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut val = || it.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--control" => control = Some(val()?.clone()),
            "--thickness" => thickness = Some(num(arg, val()?)?),
            "--kerf" => a.cfg.kerf = Some(num(arg, val()?)?),
            "--res" => a.cfg.resolution = Some(num(arg, val()?)?),
            "--sheet" => {
                let v: Vec<f64> = val()?
                    .split(',')
                    .map(|v| num(arg, v))
                    .collect::<Result<_, _>>()?;
                let [x0, y0, x1, y1] = v[..] else {
                    return Err("--sheet takes xmin,ymin,xmax,ymax (mm)".into());
                };
                a.cfg.sheet = Some(Sheet {
                    min: [x0, y0],
                    max: [x1, y1],
                });
            }
            "--offset-path" => a.cfg.offset_path = true,
            "--tabs" => a.cfg.process.tabs = Some(num(arg, val()?)?),
            "--cut-power" => a.cfg.process.cut_power = Some(num(arg, val()?)?),
            "--water" => a.cfg.process.jet.water = Some(code_pair(arg, val()?)?),
            "--abrasive" => a.cfg.process.jet.abrasive = Some(code_pair(arg, val()?)?),
            "--out" => a.out = PathBuf::from(val()?),
            "--format" => {
                a.brief = match val()?.as_str() {
                    "brief" => true,
                    "json" => false,
                    f => return Err(format!("--format {f}: use json or brief")),
                }
            }
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s if program.is_none() => program = Some(PathBuf::from(s)),
            s => return Err(format!("one program at a time, not also {s}")),
        }
    }
    a.program = program.ok_or("no program given")?;
    a.cfg.control = control.ok_or("--control is required")?;
    a.cfg.thickness = thickness.ok_or("--thickness is required")?;
    Ok(a)
}

fn save(dir: &Path, file: String, text: &str) -> Result<(), String> {
    let p = dir.join(file);
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
}

fn brief(r: &Report) {
    println!(
        "{}: {} cuts, {:.1} mm cut, {} errors, {} warnings",
        r.program,
        r.cuts.len(),
        r.cut_length_mm,
        r.errors,
        r.warnings
    );
    for p in &r.pieces {
        let size = [0, 1].map(|k| p.box_mm[1][k] - p.box_mm[0][k]);
        let freed = p
            .freed_by_cut
            .map_or(String::new(), |c| format!(", let go by cut {c}"));
        println!(
            "  {}: {:.2} by {:.2} mm, {:.1} mm2, {} openings{freed}",
            p.name, size[0], size[1], p.area_mm2, p.openings
        );
    }
    for i in r.issues.iter().take(30) {
        println!("  line {} {:?} {}: {}", i.line, i.severity, i.rule, i.text);
    }
    if r.issues.len() > 30 {
        println!("  and {} more in the report", r.issues.len() - 30);
    }
    println!("verdict: {}", if r.pass { "PASS" } else { "FAIL" });
}

/// A part of the program's file name as text.
fn part(n: Option<&std::ffi::OsStr>) -> &str {
    n.and_then(|n| n.to_str()).unwrap_or("program")
}

fn go(a: &Args) -> Result<bool, String> {
    let text = limits::read_text(&a.program, "the program", limits::MAX_PROGRAM_BYTES)?;
    let name = part(a.program.file_name());
    let stem = part(a.program.file_stem());
    let o = nc2sc_sheet::run(&text, name, &a.cfg)?;
    std::fs::create_dir_all(&a.out).map_err(|e| format!("{}: {e}", a.out.display()))?;
    let json = serde_json::to_string_pretty(&o.report).map_err(|e| e.to_string())?;
    let design = serde_json::to_string(&script::script(&o.report)).map_err(|e| e.to_string())?;
    save(&a.out, format!("{stem}.sheet.json"), &json)?;
    save(&a.out, format!("{stem}.solidcraft.json"), &design)?;
    save(&a.out, format!("{stem}.svg"), &svg::svg(&o))?;
    if a.brief {
        brief(&o.report);
    } else {
        println!("{json}");
    }
    Ok(o.report.pass)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = parse(&args).map_err(|e| {
        if e.is_empty() {
            USAGE.to_string()
        } else {
            format!("sheet-sim: {e}\n{USAGE}")
        }
    });
    match done.and_then(|a| go(&a).map_err(|e| format!("sheet-sim: {e}"))) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
