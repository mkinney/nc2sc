//! The English texts of `src/main.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("main.usage", "usage:
  gcode-sim <program.nc> --control <linuxcnc|tormach|fanuc|centroid|haas|grbl|grblhal|mach3|mach4|mazak|okuma|sinumerik>
            --stock <spec>|--bar <spec> [--tools <table>] [--model <part.stl|part.step>] [--model-units mm|inch]
            [--model-offset X,Y,Z] [--tol <mm>] [--res <mm>] [--units mm|inch]
            [--facts <ncfacts dir>] [--out <dir>] [--format json|brief] [--chord <mm>]
            [--probe X,Y]... [--other-setup xmin,ymin,xmax,ymax]...
            [--drill-angle <deg>] [--spot-angle <deg>] [--rebuild]
            [--travel <spec>] [--work-offset G54=X,Y[,Z]]... [--tool-length T1=<mm>]...
            [--fixture xmin,ymin,zmin,xmax,ymax,zmax]... [--lang <tag>]
            [--time] [--rapid <mm/min>|X,Y,Z] [--tool-change <s>]
            [--bar-x X,X] [--a90-top front|back] [--a-line Y,Z] [--chuck D,X] [--tailstock D,X]
            [--spindle-nose <mm>] [--through <mm>] [--cut-off X]... [--before <program.nc>]...
  gcode-sim --version

--stock: X,Y,Z (a size in mm, centred on X0 Y0, top at Z0), or xmin,ymin,zmin,xmax,ymax,zmax
(mm), or model[,XY,TOP] (the model's box grown by XY mm on each side and TOP mm on top).
--bar: a bar in an A axis along X that turns with G0 between the cuts, instead of --stock:
round,<diameter> or square,<side> (mm). A model is then the part at A0. With it:
  --bar-x: the X of the two ends of the bar outside of the chuck, for example -110,0.
  --a90-top: the side that is on top after a turn from A0 to A90: front (Y-) or back (Y+). Needed
  but on Haas; look at your machine.
  --a-line: the Y and Z of the line that A turns about (default 0,0).
  --chuck, --tailstock: a cylinder about that line: its diameter and the X of its front face.
  --spindle-nose: the diameter of the spindle nose above the holder of the tools list.
  --through: how far a tool may come out below the bar (default 0).
  --cut-off: the X where the part is sawn off the bar later: the bar past it is not compared with the
  model. Two of them for a part between two saw cuts.
  --before: a program that cuts the same bar before <program.nc>; give one for each, in order.
--tools: one tool per line `<T> <flat|ball|bull|drill|chamfer|tap|threadmill> <diameter>
[r=<corner>] [angle=<deg>] [tip=<diameter>] [pitch=<pitch>|tpi=<n>] [f=feed|pitch] [flute=<length>]
[shank=<diameter>] [stickout=<length> holder=<diameter>x<length>,...]`, `units mm|inch` lines.
tip: the flat end of a chamfer tool. f: what F is for a tap on Mazak in G94. flute, shank, stickout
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
--lang: the language of the texts, for example en. Without it, the one of LC_ALL, LC_MESSAGES or
LANG; a language that has no texts here is English.
Writes <out>/<name>.part.stl, .part.3mf, .deviation.ply, .deviation.3mf and .report.json. These files of
an earlier run are removed first. An output is never written over an input.
Exit 0: no error and within tolerance (and the rebuilt model matches the cut); 1: not so; 2: usage."),
    ("main.version", "gcode-sim {version}"),
    ("main.bad_number_in", "bad number `{number}` in `{given}`"),
    ("main.unit_use_inch", "unit `{given}`: use mm or inch"),
    ("main.stock_model_takes_two", "--stock model takes two margins: model,XY,TOP"),
    ("main.stock_takes_numbers_size", "--stock takes 3 numbers (size) or 6 (min and max corners)"),
    ("main.needs_value", "{arg} needs a value"),
    ("main.option_bad_number", "{arg}: bad number `{number}`"),
    ("main.tool_table", "the tool table"),
    ("main.model_offset_takes", "--model-offset takes X,Y,Z"),
    ("main.probe_takes", "--probe takes X,Y (mm)"),
    ("main.other_setup_takes_xmin", "--other-setup takes xmin,ymin,xmax,ymax (mm)"),
    ("main.fixture_takes_xmin_ymin", "--fixture takes xmin,ymin,zmin,xmax,ymax,zmax (mm)"),
    ("main.not_text", "{arg}: `{given}` is not UTF-8 text"),
    ("main.format_use_json_brief", "format `{given}`: use json or brief"),
    ("main.program_time_not_also", "one program at a time, not also `{given}`"),
    ("main.unknown_option", "unknown option {given}"),
    ("main.no_program_given", "no program given"),
    ("main.control_required", "--control is required"),
    ("main.stock_required", "--stock is required"),
    ("main.tol_chord_must_above", "--tol and --chord must be above 0"),
    ("main.model", "the model"),
    ("main.error", "1 error"),
    ("main.errors", "{count} errors"),
    ("main.out_tolerance", "out of tolerance"),
    ("main.rebuilt_model_differs", "the rebuilt model differs"),
    ("main.fail", "FAIL ({why})"),
    ("main.program", "the program"),
    ("main.probe_outside_stock", "probe X{x} Y{y}: outside the stock"),
    ("main.deviation", ", deviation {by} mm"),
    ("main.probe_top_last_cut", "probe X{x} Y{y}: top Z{z} mm, last cut by line {line}{deviation}"),
    ("main.counts", "{program}: {errors} errors, {warnings} warnings, {rapid_into_stock} rapids into stock, {feed_plunges} feed plunges"),
    ("main.deviation_line", "deviation at tol {tolerance_mm} mm, res {resolution_mm} mm: max over-cut {over} mm (line {over_line}), max under-cut {under} mm (line {under_line}), uncut stock left {left} mm ({uncut_columns_over_tol} columns over tol, {uncut_columns_excluded} more given to another setup): {result}"),
    ("main.issue_line", "  line {line} {severity} {rule}: {text}"),
    ("main.verdict", "verdict: {verdict}"),
    ("main.within_tolerance", "within tolerance"),
    ("main.pass", "PASS"),
    ("main.fail_only", "FAIL"),
];
