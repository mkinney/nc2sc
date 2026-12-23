//! The English texts of `sheet/src/main.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.main.usage", "usage:
  sheet-sim <program.nc> --control tormach-plasma --thickness <mm> [--kerf <mm>]
            [--sheet xmin,ymin,xmax,ymax] [--offset-path] [--res <mm>] [--out <dir>]
            [--format json|brief] [--lang <tag>]
  sheet-sim <program.nc> --control sodick-mark25|sodick-ln2w --thickness <mm>
            [--offset H001=0.165,H002=0.145] [--kerf <mm>|C001=0.33,C002=0.29]
            [--units mm|inch] [the other options above]

--thickness: the thickness of the sheet (mm); its top is at Z0.
--kerf: the kerf width (mm). Without it, from the tool comment (T1 ... - KERF 1.5).
--sheet: the sheet's corners (mm, the program's coordinates). Without it, a margin round the cuts.
--offset-path: the CAM moved the path by half a kerf already, so a program with no G41 or G42 is
right as it is.
--offset: wire EDM: the value (mm) of each offset register of the control that the program uses.
--kerf C001=0.33: wire EDM: the kerf width (mm) of each cutting condition. Without --kerf, twice the
offset: the wire's radius and its gap on each side.
--units: wire EDM: the unit that the control is set to, for a program with no G20 or G21.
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
