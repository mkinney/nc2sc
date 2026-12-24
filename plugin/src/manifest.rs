//! `plugin.json`, made from the converter's own options so that the dialog and the code cannot drift.
//! Provenance: our own code; the fields are SolidCraft's, as its `docs/plugins.md` (v0.67.0)
//! describes them.

use gcode_sim::catalog::t;
use nc2sc_convert::options::{CONTROLS, DEFAULT_CELL_MM};
use serde_json::{Value, json};

/// The plugin's id: its folder name and the prefix of its importer (`nc2sc.open`).
pub const ID: &str = "nc2sc";
/// The one entry, the importer.
pub const ENTRY: &str = "open";
/// The files that it opens.
pub const EXTENSIONS: [&str; 3] = ["nc", "tap", "ngc"];
/// The repository of its releases (the owner's answer on #22).
pub const UPDATES_REPO: &str = "mkinney/solidcraft-nc2sc";
/// The SolidCraft that it is built and tested against (wit/plugin.wit, CI).
pub const MIN_HOST_VERSION: &str = "0.67.0";
/// The point angles that the dialog starts with, those of the web page (#54). 0 assumes nothing.
const DRILL_ANGLE: f64 = 118.0;
const SPOT_ANGLE: f64 = 90.0;

/// The name of a control in the list. They are names, the same in every language.
fn control_name(id: &str) -> &'static str {
    match id {
        "fanuc" => t("plugin.manifest.fanuc"),
        "haas" => t("plugin.manifest.haas"),
        "linuxcnc" => t("plugin.manifest.linuxcnc"),
        "tormach" => t("plugin.manifest.tormach"),
        "centroid" => t("plugin.manifest.centroid"),
        "grbl" => t("plugin.manifest.grbl"),
        "grblhal" => t("plugin.manifest.grblhal"),
        "mach3" => t("plugin.manifest.mach3"),
        "mach4" => t("plugin.manifest.mach4"),
        "mazak" => t("plugin.manifest.mazak"),
        "okuma" => t("plugin.manifest.okuma"),
        "sinumerik" => t("plugin.manifest.sinumerik"),
        _ => "",
    }
}

/// The dialog. The control is required and has no default, so SolidCraft keeps **Open** off until the
/// user chooses one.
fn input_schema() -> Value {
    let controls: Vec<Value> = CONTROLS
        .iter()
        .map(|id| json!({"const": id, "title": control_name(id)}))
        .collect();
    let angle = |title: &str, default: f64| {
        json!({"type": "number", "title": title, "description": t("plugin.manifest.angle_help"),
            "default": default, "minimum": 0, "exclusiveMaximum": 180})
    };
    json!({
        "type": "object",
        "title": t("plugin.manifest.title"),
        "x-solidcraft-icon": "icons/nc2sc.svg",
        "x-solidcraft-field-order": "declared",
        "required": ["control"],
        "properties": {
            "control": {"type": "string", "title": t("plugin.manifest.control"),
                "description": t("plugin.manifest.control_help"), "oneOf": controls},
            "units": {"type": "string", "title": t("plugin.manifest.units"),
                "description": t("plugin.manifest.units_help"), "default": "program", "oneOf": [
                    {"const": "program", "title": t("plugin.manifest.units_program")},
                    {"const": "mm", "title": t("plugin.manifest.units_mm")},
                    {"const": "inch", "title": t("plugin.manifest.units_inch")}]},
            "stock": {"type": "string", "title": t("plugin.manifest.stock"),
                "description": t("plugin.manifest.stock_help"), "maxLength": 200},
            "tools": {"type": "string", "title": t("plugin.manifest.tools"),
                "description": t("plugin.manifest.tools_help"), "maxLength": 20000},
            "drill_angle": angle(t("plugin.manifest.drill_angle"), DRILL_ANGLE),
            "spot_angle": angle(t("plugin.manifest.spot_angle"), SPOT_ANGLE),
            "cell_mm": {"type": "number", "title": t("plugin.manifest.cell"),
                "description": t("plugin.manifest.cell_help"), "default": DEFAULT_CELL_MM,
                "minimum": 0.01, "maximum": 10}
        }
    })
}

/// The whole manifest. It asks for no permission. The limits stay under SolidCraft's default ceilings,
/// so that Install asks for nothing more; an import itself runs without them ("Limits" of importers).
pub fn manifest() -> Value {
    json!({
        "id": ID,
        "name": t("plugin.manifest.name"),
        "version": env!("CARGO_PKG_VERSION"),
        "description": t("plugin.manifest.description"),
        "min_host_version": MIN_HOST_VERSION,
        "updates": {"github": UPDATES_REPO},
        "capabilities": ["formats@0.2"],
        "runtime": {
            "module": format!("{ID}.wasm"),
            "commands": [],
            "entries": [{
                "name": ENTRY,
                "kind": "importer",
                "extensions": EXTENSIONS,
                "label": t("plugin.manifest.files"),
                "file_first": true,
                "input_schema": input_schema()
            }],
            "limits": {"fuel": 100_000_000_000_u64, "memory_mib": 128, "deadline_ms": 30_000}
        }
    })
}
