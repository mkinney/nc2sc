//! sheet-sim command line: reads one 2D cutting program and writes the SolidCraft script, a
//! picture and the JSON report. Provenance: our own code.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gcode_sim::catalog::{f1, f2, from_command_line, names, set_language, t, tr};
use gcode_sim::found::STOPS;
use gcode_sim::issue::Issue;
use gcode_sim::limits;
use gcode_sim::outputs::Outputs;
use gcode_sim::shown::{complain, print, shown};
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

fn parse(args: &[OsString]) -> Result<Args, String> {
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
    while let Some(given) = it.next() {
        let arg = &*given.to_string_lossy();
        let mut val = || {
            let v = it.next().ok_or(tr!("sheet.main.needs_value", arg = arg))?;
            let text = v.to_str().map(String::from);
            text.ok_or_else(|| tr!("main.not_text", arg = arg, given = v.to_string_lossy()))
        };
        match arg {
            "--control" => control = Some(val()?),
            "--thickness" => thickness = Some(num(arg, &val()?)?),
            "--kerf" => {
                let v = val()?;
                if v.contains('=') {
                    a.cfg.wire.kerfs = wire::Options::list(arg, 'C', &v)?;
                } else {
                    a.cfg.kerf = Some(num(arg, &v)?);
                }
            }
            "--offset" => a.cfg.wire.offsets = wire::Options::list(arg, 'H', &val()?)?,
            "--units" => a.cfg.wire.units = Some(wire::Options::unit(&val()?)?),
            "--res" => a.cfg.resolution = Some(num(arg, &val()?)?),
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
            "--tabs" => a.cfg.process.tabs = Some(num(arg, &val()?)?),
            "--may-stay" => {
                let v: Vec<f64> = val()?
                    .split(',')
                    .map(|v| num(arg, v))
                    .collect::<Result<_, _>>()?;
                let [x, y] = v[..] else {
                    return Err(t("sheet.main.may_stay_takes_x_y").into());
                };
                a.cfg.process.may_stay.push([x, y]);
            }
            "--cut-power" => a.cfg.process.cut_power = Some(num(arg, &val()?)?),
            "--water" => a.cfg.process.jet.water = Some(code_pair(arg, &val()?)?),
            "--abrasive" => a.cfg.process.jet.abrasive = Some(code_pair(arg, &val()?)?),
            "--out" => {
                let dir = it.next().map(PathBuf::from);
                a.out = dir.ok_or(tr!("sheet.main.needs_value", arg = arg))?;
            }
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
            _ if program.is_none() => program = Some(PathBuf::from(given)),
            s => return Err(tr!("sheet.main.program_time_not_also", given = s)),
        }
    }
    a.program = program.ok_or(t("sheet.main.no_program_given"))?;
    a.cfg.control = control.ok_or(t("sheet.main.control_required"))?;
    a.cfg.thickness = thickness.ok_or(t("sheet.main.thickness_required"))?;
    Ok(a)
}

/// Every file that a run can write, by what follows the program's name; the report is written last.
const SUFFIXES: &[&str] = &[".sheet.solidcraft.json", ".svg", ".sheet.json"];

/// What `--format brief` prints.
fn brief(r: &Report) -> String {
    let mut lines = vec![tr!(
        "sheet.main.counts",
        program = r.program,
        cuts = r.cuts.len(),
        length = f1(r.cut_length_mm),
        errors = r.errors,
        warnings = r.warnings
    )];
    for p in &r.pieces {
        let size = [0, 1].map(|k| p.box_mm[1][k] - p.box_mm[0][k]);
        let freed = p
            .freed_by_cut
            .map_or(String::new(), |c| tr!("sheet.main.let_go_cut", cut = c));
        lines.push(tr!(
            "sheet.main.piece_line",
            piece = p.name,
            x = f2(size[0]),
            y = f2(size[1]),
            area = f1(p.area_mm2),
            openings = p.openings,
            freed = freed
        ));
    }
    // The error of a run that ended early is never left out.
    let stop = |i: &&Issue| STOPS.contains(&i.rule);
    let (first, rest): (Vec<_>, Vec<_>) = r.issues.iter().partition(stop);
    for i in first.into_iter().chain(rest).take(30) {
        lines.push(tr!(
            "sheet.main.issue_line",
            line = i.line,
            severity = names::severity(i.severity),
            rule = i.rule,
            text = i.text
        ));
    }
    if r.issues.len() > 30 {
        lines.push(tr!("sheet.main.more_report", count = r.issues.len() - 30));
    }
    lines.push(tr!(
        "sheet.main.verdict",
        verdict = if r.pass {
            t("sheet.main.pass")
        } else {
            t("sheet.main.fail")
        }
    ));
    lines.join("\n") + "\n"
}

fn go(a: &Args) -> Result<bool, String> {
    let file = a.program.file_name().unwrap_or(a.program.as_os_str());
    let stem = Path::new(file).file_stem().unwrap_or(file);
    let mut files = Outputs::begin(&a.out, stem, SUFFIXES, &[&a.program])?;
    let text = limits::read_text(
        &a.program,
        t("sheet.main.program"),
        limits::MAX_PROGRAM_BYTES,
    )?;
    let o = nc2sc_sheet::run(&text, &shown(&file.to_string_lossy()), &a.cfg)?;
    let json = serde_json::to_string_pretty(&o.report).map_err(|e| e.to_string())?;
    let design = serde_json::to_string(&script::script(&o.report)).map_err(|e| e.to_string())?;
    files.add(".sheet.solidcraft.json", design.as_bytes())?;
    files.add(".svg", svg::svg(&o).as_bytes())?;
    files.add(".sheet.json", json.as_bytes())?;
    files.finish()?;
    if a.brief {
        print(&brief(&o.report))?;
    } else {
        print(&format!("{json}\n"))?;
    }
    Ok(o.report.pass)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let words = args.iter().map(|a| a.to_string_lossy().into_owned());
    set_language(&from_command_line(&words.collect::<Vec<_>>()));
    let done = parse(&args).map_err(|e| {
        if e.is_empty() {
            t(USAGE).to_string()
        } else {
            tr!(
                "sheet.main.error_and_usage",
                error = shown(&e),
                usage = t(USAGE)
            )
        }
    });
    match done.and_then(|a| go(&a).map_err(|e| format!("sheet-sim: {}", shown(&e)))) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            complain(&e);
            ExitCode::from(2)
        }
    }
}
