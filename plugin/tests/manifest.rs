//! `plugin.json`: what the dialog asks, and that its choices and defaults are the converter's.
//! Provenance: our own code.

use nc2sc_convert::options::{self, CONTROLS};
use nc2sc_plugin::manifest::manifest;
use serde_json::{Map, Value};

fn schema() -> Value {
    manifest()["runtime"]["entries"][0]["input_schema"].clone()
}

/// The control is asked for: required, with no default, and with every control of the converter.
#[test]
fn the_control_is_asked_for_and_never_assumed() {
    let s = schema();
    assert_eq!(s["required"], serde_json::json!(["control"]));
    let control = &s["properties"]["control"];
    assert!(control.get("default").is_none());
    let options = control["oneOf"].as_array().unwrap();
    let ids: Vec<&str> = options
        .iter()
        .map(|o| o["const"].as_str().unwrap())
        .collect();
    assert_eq!(ids, CONTROLS);
    assert!(
        options
            .iter()
            .all(|o| !o["title"].as_str().unwrap().is_empty())
    );
    assert_eq!(manifest()["runtime"]["entries"][0]["file_first"], true);
}

/// The converter takes every default and every choice of the dialog.
#[test]
fn the_converter_takes_what_the_dialog_can_send() {
    let s = schema();
    let fields = s["properties"].as_object().unwrap();
    let mut defaults = Map::new();
    for (key, f) in fields {
        if let Some(v) = f.get("default") {
            defaults.insert(key.clone(), v.clone());
        }
    }
    let assumed = options::parse(&Value::Object(defaults.clone())).unwrap();
    assert_eq!(
        (assumed.assumed.drill, assumed.assumed.spot),
        (Some(118.0), Some(90.0))
    );
    for (key, f) in fields {
        for option in f["oneOf"].as_array().into_iter().flatten() {
            let mut one = defaults.clone();
            one.insert(key.clone(), option["const"].clone());
            options::parse(&Value::Object(one)).unwrap();
        }
    }
}

/// No permission is asked for, the texts fit SolidCraft's limits, and the icon is in the package.
#[test]
fn the_manifest_asks_for_nothing_and_fits() {
    let m = manifest();
    assert!(m["runtime"].get("permissions").is_none());
    assert_eq!(m["runtime"]["commands"], serde_json::json!([]));
    assert!(m["description"].as_str().unwrap().chars().count() <= 240);
    assert!(m["name"].as_str().unwrap().chars().count() <= 80);
    assert!(m.to_string().len() < 16 << 10);
    let icon = schema()["x-solidcraft-icon"].as_str().unwrap().to_string();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(icon);
    let svg = std::fs::read_to_string(path).unwrap();
    assert!(svg.contains("viewBox=\"0 0 64 64\""));
}

/// CI runs the cases with the oldest SolidCraft that the manifest allows (#151): the one that the
/// scripts pin, the newest stable release when it was pinned (#233).
#[test]
fn ci_has_the_oldest_solidcraft_of_the_manifest() {
    let pinned = format!(
        "\nVERSION={}\n",
        manifest()["min_host_version"].as_str().unwrap()
    );
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for script in [
        "tools/gcode-rebuild/install-solidcraft.sh",
        "web/tests/solidcraft.sh",
        "sheet/tests/solidcraft.sh",
    ] {
        let text = std::fs::read_to_string(root.join(script)).unwrap();
        assert!(text.contains(&pinned), "{script}");
    }
}
