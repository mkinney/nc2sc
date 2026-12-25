//! The English texts of `sheet/src/main.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("sheet.main.usage", "usage:
  sheet-sim <program.nc> --control <name> --thickness <mm> [--kerf <mm>]
            [--sheet xmin,ymin,xmax,ymax] [--offset-path] [--res <mm>] [--out <dir>]
            [--tabs <mm>] [--may-stay <x>,<y>]... [--cut-power <S>] [--water <on>,<off>] [--abrasive <on>,<off>]
            [--format json|brief] [--lang <tag>]
  sheet-sim <program.nc> --control sodick-mark25|sodick-ln2w --thickness <mm>
            [--offset H001=0.165,H002=0.145] [--kerf <mm>|C001=0.33,C002=0.29]
            [--units mm|inch] [the options above, but not the --tabs line]

--control: tormach-plasma, grbl-laser or waterjet-iso; wire EDM: sodick-mark25 or sodick-ln2w.
--thickness: the thickness of the sheet (mm); its top is at Z0.
--kerf: the kerf width (mm). Without it, from the tool comment (T1 ... - KERF 1.5).
--sheet: the sheet's corners (mm, the program's coordinates). Without it, a margin round the cuts.
--offset-path: the CAM moved the path by half a kerf already, so a program with no G41 or G42 is
right as it is.
--tabs: the widest tab (mm) that the cuts leave on purpose. A cut that stops before its own path
with a wider gap is an error up to five kerfs, and an open cut (a warning) past them.
--may-stay: a place (mm, the program's coordinates) in scrap that may stay on the sheet, in a notch
of a part that comes out. Without it, such scrap is an error: it can be a piece that you want. Give
the option once for each notch; the others are still errors.
--cut-power: grbl-laser: a lower S marks the sheet, it does not cut through.
--water, --abrasive: waterjet-iso: the M codes, such as M10,M11. --water is needed; leave
--abrasive out for a job with water only.
--offset: wire EDM: the value (mm) of each offset register of the control that the program uses.
--kerf C001=0.33: wire EDM: the kerf width (mm) of each cutting condition. Without --kerf, twice the
offset: the wire's radius and its gap on each side.
--units: wire EDM: the unit that the control is set to, for a program with no G20 or G21.
--res: the step of the grid (mm), at most a third of the kerf. Without it, a tenth of the kerf.
--lang: the language of the texts, for example en. Without it, the one of LC_ALL, LC_MESSAGES or
LANG; a language that has no texts here is English.
Writes <out>/<name>.sheet.solidcraft.json, .svg and .sheet.json. These files of an earlier run are
removed first. An output is never written over an input.
Exit 0: no error; 1: an error in the program; 2: usage."),
    ("sheet.main.bad_number", "{name}: bad number `{number}`"),
    ("sheet.main.needs_value", "{arg} needs a value"),
    ("sheet.main.sheet_takes_xmin_ymin", "--sheet takes xmin,ymin,xmax,ymax (mm)"),
    ("sheet.main.may_stay_takes_x_y", "--may-stay takes one place, x,y (mm); give the option again for another one"),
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
