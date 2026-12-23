//! The toolpath's colours in the design: one for each tool, red for rapids, where SolidCraft draws
//! them (#22). They were on the wires, where SolidCraft reads them for brush strokes only, so every
//! line was drawn in its one sketch colour.
//! Provenance: our own program and code.

use std::collections::{BTreeMap, BTreeSet};

use nc2sc_convert::{MemoryHost, cut, options};
use serde_json::{Value, json};

/// Ten tools, each with a slot, then the first one again.
fn design() -> Value {
    let mut program = String::from("G21 G90 G17\nG54\n");
    let mut tools = Vec::new();
    for tool in (1..=10).chain([1]) {
        let y = tool * 8;
        program += &format!("T{tool} M6\nS5000 M3\nG0 X-60. Y{y}.\nG43 H{tool} Z5.\n");
        program += "G0 Z-1.\nG1 X60. F500.\nG0 Z5.\n";
        tools.push(format!("T{tool} flat 4"));
    }
    program += "M5\nM30\n";
    tools.pop();
    let options = json!({"control": "fanuc", "stock": "0,0,-5,50,90,0", "tools": tools.join(";"),
        "cell_mm": 0.5});
    let mut host = MemoryHost::default();
    let done = cut(
        &program,
        "a.nc",
        &options::parse(&options).unwrap(),
        &mut host,
    )
    .unwrap();
    done.write_design(&mut host).unwrap();
    serde_json::from_slice(&host.design).unwrap()
}

#[test]
fn each_tool_has_its_own_colour_and_rapids_are_red() {
    let design = design();
    let mut feeds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut rapids = BTreeSet::new();
    for f in design["features"].as_array().unwrap() {
        if f["type"] != "sketch" {
            continue;
        }
        let name = f["name"].as_str().unwrap();
        let colour = &f["sketch"]["view"]["color"];
        assert_eq!(colour.as_array().map(Vec::len), Some(3), "{name}: {colour}");
        if name.contains(" - rapid") {
            rapids.insert(colour.to_string());
        } else {
            let tool = name.rsplit(' ').next().unwrap().to_string();
            feeds.entry(tool).or_default().insert(colour.to_string());
        }
    }
    assert_eq!(rapids.len(), 1, "{rapids:?}");
    assert_eq!(feeds.len(), 10, "{feeds:?}");
    // A tool that comes back keeps its colour, and no two tools share one.
    assert!(feeds.values().all(|c| c.len() == 1), "{feeds:?}");
    let all: BTreeSet<&String> = feeds.values().flatten().collect();
    assert_eq!(all.len(), 10, "{feeds:?}");
    assert!(all.is_disjoint(&rapids.iter().collect()));
}
