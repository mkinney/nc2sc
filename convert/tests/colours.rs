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

/// SolidCraft v0.67 gives a sketch's colour to its drawn curves only, those with `fit` points
/// (`crates/engine/src/view.rs`); the others are references, in one colour. `fit` has at most 500
/// points, and with three or more only the degree keeps the corners sharp (`crates/sketch/src/wire.rs`).
#[test]
fn every_wire_is_a_drawn_curve_so_it_takes_the_colour() {
    let mut program = String::from("G21 G90 G17\nG54\nT1 M6\nS5000 M3\nG43 H1 Z5.\nG0 X0. Y0.\n");
    program += "G1 Z-1. F500.\n";
    for k in 1..=1200 {
        // A zigzag: no point lies on the line between its neighbours, which would leave it out (#151).
        program += &format!("X{}. Y{}.\n", k % 7, k % 2 * 3);
    }
    program += "G0 Z5.\nM5\nM30\n";
    let options = json!({"control": "fanuc", "stock": "-5,-5,-5,15,15,0", "tools": "T1 flat 4",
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
    let design: Value = serde_json::from_slice(&host.design).unwrap();
    let (mut lines, mut longer, mut feed) = (0, 0, Vec::new());
    for f in design["features"].as_array().unwrap() {
        for w in f["sketch"]["wires"].as_array().into_iter().flatten() {
            let pts = w["pts"].as_array().unwrap();
            assert_eq!(w["fit"], w["pts"], "{}", w["id"]);
            assert!((2..=500).contains(&pts.len()), "{}", pts.len());
            if pts.len() == 2 {
                assert!(w.get("control").is_none());
                lines += 1;
            } else {
                assert_eq!(w["control"], json!({"degree": 1}));
                longer += 1;
            }
            if f["name"].as_str().unwrap().contains(" - feed") {
                feed.push(pts.clone());
            }
        }
    }
    assert!(lines > 0 && longer >= 3, "{lines} {longer}");
    // The long cut is in several wires, each from where the one before ends: no move is lost.
    assert!(feed.windows(2).all(|w| w[0].last() == w[1].first()));
    assert_eq!(feed.iter().map(|w| w.len() - 1).sum::<usize>(), 1201);
}
