//! The English texts of `plugin/src/manifest.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("plugin.manifest.name", "nc2sc G-code Importer"),
    ("plugin.manifest.description", "Opens a 3-axis milling program (.nc, .tap, .ngc) as the part that it cuts, with the toolpath of each tool and a group for each operation. Lists what is wrong in the program. Not a safety check."),
    ("plugin.manifest.files", "G-code milling program"),
    ("plugin.manifest.title", "Open a G-code program"),
    ("plugin.manifest.control", "Control"),
    ("plugin.manifest.control_help", "The control that the program is for. The same G-code can cut differently on another control."),
    ("plugin.manifest.fanuc", "FANUC (ISO)"),
    ("plugin.manifest.haas", "Haas"),
    ("plugin.manifest.linuxcnc", "LinuxCNC"),
    ("plugin.manifest.tormach", "Tormach PathPilot"),
    ("plugin.manifest.centroid", "Centroid CNC12"),
    ("plugin.manifest.grbl", "Grbl"),
    ("plugin.manifest.grblhal", "grblHAL"),
    ("plugin.manifest.mach3", "Mach3"),
    ("plugin.manifest.mach4", "Mach4"),
    ("plugin.manifest.mazak", "Mazak EIA/ISO"),
    ("plugin.manifest.okuma", "Okuma OSP"),
    ("plugin.manifest.sinumerik", "SINUMERIK"),
    ("plugin.manifest.units", "Unit before G20 or G21"),
    ("plugin.manifest.units_help", "Used only for moves before the program gives its unit."),
    ("plugin.manifest.units_program", "Not known (an error if the program moves first)"),
    ("plugin.manifest.units_mm", "mm"),
    ("plugin.manifest.units_inch", "inch"),
    ("plugin.manifest.stock", "Stock in mm (empty: guess it)"),
    ("plugin.manifest.stock_help", "X,Y,Z is a block of that size with X0 Y0 at its centre and Z0 on its top. xmin,ymin,zmin,xmax,ymax,zmax gives its corners. Empty: a guess from the toolpath, and the report says so."),
    ("plugin.manifest.tools", "Tools that the program does not describe"),
    ("plugin.manifest.tools_help", "One tool after the other with ; between them, for example: units mm; T1 drill 6 angle=118; T2 flat 6; T3 ball 10; T4 bull 12 r=1. A tool without a shape cuts nothing here, and that is an error."),
    ("plugin.manifest.drill_angle", "Drill point angle (degrees)"),
    ("plugin.manifest.spot_angle", "Spot drill angle (degrees)"),
    ("plugin.manifest.angle_help", "Used only for a plain drill whose comment gives no angle; the report lists each such tool. 0: assume nothing, and such a tool is an error."),
    ("plugin.manifest.cell", "Grid cell (mm)"),
    ("plugin.manifest.cell_help", "A smaller cell shows more detail and takes longer. For a large stock the cell is made larger, and the report says so."),
];
