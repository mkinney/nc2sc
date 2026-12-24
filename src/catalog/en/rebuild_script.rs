//! The English texts of `src/rebuild/script.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("rebuild.script.sketch", "{name} sketch"),
    ("rebuild.script.top_mm", "{top} mm"),
    ("rebuild.script.point", "{name} point"),
    ("rebuild.script.stock", "Stock"),
    ("rebuild.script.lines", "{kind} {number} (lines {from}-{to})"),
    ("rebuild.script.hole_line", "Hole {number} D{diameter} (line {line})"),
    ("rebuild.script.camcraftlabs_part_cuts_rebuilt", "CamCraftLabs#668: the part that {program} cuts on {control}, rebuilt by gcode-sim {version} from the program. Make the design with: solidcraft-cli run <this file> --save part.sc --out part.step."),
    ("rebuild.script.simulation_found_errors_program", " The simulation found {errors} errors in the program: do not trust this model."),
    ("rebuild.script.model_not_whole_cut", " The model is not the whole cut; not rebuilt: "),
    ("rebuild.script.not_compared_with_simulation", " Not compared with the simulation: "),
];
