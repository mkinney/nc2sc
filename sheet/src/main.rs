//! sheet-sim command line: reads one 2D cutting program and writes the SolidCraft script, a
//! picture and the JSON report. Provenance: our own code.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::catalog::{f1, f2, from_command_line, names, set_language, t, tr};
use gcode_sim::limits;
use nc2sc_sheet::field::Sheet;
use nc2sc_sheet::process::{ProcessOptions, code_pair};
use nc2sc_sheet::{Config, Report, script, svg, wire};

const USAGE: &str = "sheet.main.usage";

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
        .ok_or(tr!("sheet.main.bad_number", name = name, number = v))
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
            wire: wire::Options::default(),
            process: ProcessOptions::default(),
        },
        out: PathBuf::from("."),
        brief: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut val = || it.next().ok_or(tr!("sheet.main.needs_value", arg = arg));
        match arg.as_str() {
            "--control" => control = Some(val()?.clone()),
            "--thickness" => thickness = Some(num(arg, val()?)?),
            "--kerf" => {
                let v = val()?;
                if v.contains('=') {
                    a.cfg.wire.kerfs = wire::Options::list(arg, 'C', v)?;
                } else {
                    a.cfg.kerf = Some(num(arg, v)?);
                }
            }
            "--offset" => a.cfg.wire.offsets = wire::Options::list(arg, 'H', val()?)?,
            "--units" => a.cfg.wire.units = Some(wire::Options::unit(val()?)?),
            "--res" => a.cfg.resolution = Some(num(arg, val()?)?),
            "--sheet" => {
                let v: Vec<f64> = val()?
                    .split(',')
                    .map(|v| num(arg, v))
                    .collect::<Result<_, _>>()?;
                let [x0, y0, x1, y1] = v[..] else {
                    return Err(t("sheet.main.sheet_takes_xmin_ymin").into());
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
                    f => return Err(tr!("sheet.main.format_use_json_brief", given = f)),
                }
            }
            // Taken before the options are read, so that their errors are in the language too.
            "--lang" => drop(val()?),
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(tr!("sheet.main.unknown_option", given = s)),
            s if program.is_none() => program = Some(PathBuf::from(s)),
            s => return Err(tr!("sheet.main.program_time_not_also", given = s)),
        }
    }
    a.program = program.ok_or(t("sheet.main.no_program_given"))?;
    a.cfg.control = control.ok_or(t("sheet.main.control_required"))?;
    a.cfg.thickness = thickness.ok_or(t("sheet.main.thickness_required"))?;
    Ok(a)
}

fn save(dir: &Path, file: String, text: &str) -> Result<(), String> {
    let p = dir.join(file);
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
}

fn brief(r: &Report) {
    println!(
        "{}",
        tr!(
            "sheet.main.counts",
            program = r.program,
            cuts = r.cuts.len(),
            length = f1(r.cut_length_mm),
            errors = r.errors,
            warnings = r.warnings
        )
    );
    for p in &r.pieces {
        let size = [0, 1].map(|k| p.box_mm[1][k] - p.box_mm[0][k]);
        let freed = p
            .freed_by_cut
            .map_or(String::new(), |c| tr!("sheet.main.let_go_cut", cut = c));
        println!(
            "{}",
            tr!(
                "sheet.main.piece_line",
                piece = p.name,
                x = f2(size[0]),
                y = f2(size[1]),
                area = f1(p.area_mm2),
                openings = p.openings,
                freed = freed
            )
        );
    }
    for i in r.issues.iter().take(30) {
        println!(
            "{}",
            tr!(
                "sheet.main.issue_line",
                line = i.line,
                severity = names::severity(i.severity),
                rule = i.rule,
                text = i.text
            )
        );
    }
    if r.issues.len() > 30 {
        println!(
            "{}",
            tr!("sheet.main.more_report", count = r.issues.len() - 30)
        );
    }
    println!(
        "{}",
        tr!(
            "sheet.main.verdict",
            verdict = if r.pass {
                t("sheet.main.pass")
            } else {
                t("sheet.main.fail")
            }
        )
    );
}

/// A part of the program's file name as text.
fn part(n: Option<&std::ffi::OsStr>) -> &str {
    n.and_then(|n| n.to_str()).unwrap_or("program")
}

fn go(a: &Args) -> Result<bool, String> {
    let text = limits::read_text(
        &a.program,
        t("sheet.main.program"),
        limits::MAX_PROGRAM_BYTES,
    )?;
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
    set_language(&from_command_line(&args));
    let done = parse(&args).map_err(|e| {
        if e.is_empty() {
            t(USAGE).to_string()
        } else {
            tr!("sheet.main.error_and_usage", error = e, usage = t(USAGE))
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
