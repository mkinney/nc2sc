//! The English texts of `sheet/src/main.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.main.usage", "usage:
  sheet-sim <program.nc> --control <name> --thickness <mm> [--kerf <mm>]
            [--sheet xmin,ymin,xmax,ymax] [--offset-path] [--res <mm>] [--out <dir>]
            [--tabs <mm>] [--cut-power <S>] [--water <on>,<off>] [--abrasive <on>,<off>]
            [--format json|brief] [--lang <tag>]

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
--lang: the language of the texts, for example en. Without it, the one of LC_ALL, LC_MESSAGES or
LANG; a language that has no texts here is English.
Writes <out>/<name>.solidcraft.json, .svg and .sheet.json.
Exit 0: no error; 1: an error in the program; 2: usage."),
    ("sheet.main.bad_number", "{name}: bad number `{number}`"),
    ("sheet.main.needs_value", "{arg} needs a value"),
    ("sheet.main.sheet_takes_xmin_ymin", "--sheet takes xmin,ymin,xmax,ymax (mm)"),
    ("sheet.main.format_use_json_brief", "--format {given}: use json or brief"),
    ("sheet.main.unknown_option", "unknown option {given}"),
    ("sheet.main.program_time_not_also", "one program at a time, not also {given}"),
    ("sheet.main.no_program_given", "no program given"),
    ("sheet.main.control_required", "--control is required"),
    ("sheet.main.thickness_required", "--thickness is required"),
    ("sheet.main.counts", "{program}: {cuts} cuts, {length} mm cut, {errors} errors, {warnings} warnings"),
    ("sheet.main.let_go_cut", ", let go by cut {cut}"),
    ("sheet.main.piece_line", "  {piece}: {x} by {y} mm, {area} mm2, {openings} openings{freed}"),
    ("sheet.main.issue_line", "  line {line} {severity} {rule}: {text}"),
    ("sheet.main.more_report", "  and {count} more in the report"),
    ("sheet.main.verdict", "verdict: {verdict}"),
    ("sheet.main.program", "the program"),
    ("sheet.main.error_and_usage", "sheet-sim: {error}\n{usage}"),
    ("sheet.main.pass", "PASS"),
    ("sheet.main.fail", "FAIL"),
];
