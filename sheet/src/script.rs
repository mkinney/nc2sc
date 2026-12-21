//! The cut sheet as a SolidCraft command script: one sketch and one extrude for each part and for
//! the skeleton, so each is a body of its own with the kerf as the gap between them.
//! `solidcraft-cli run <script> --save sheet.sc --out sheet.step` makes the design.
//! Provenance: our own code; the commands as SolidCraft 0.67.0 (MIT OR Apache-2.0) documents them.

use serde_json::{Value, json};

use crate::Report;
use crate::geom::P;
use crate::pieces::Kind;

/// To 1e-4 mm, as in the other designs of nc2sc.
fn r4(x: f64) -> f64 {
    let r = (x * 1e4).round() / 1e4;
    if r == 0.0 { 0.0 } else { r }
}

fn ring(p: &[P]) -> Value {
    let mut pts: Vec<P> = p.iter().map(|q| q.map(r4)).collect();
    pts.dedup();
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    json!({ "command": "sketch.line", "params": { "points": pts, "closed": true } })
}

/// The script: `{"note", "commands"}`. The top of the sheet is at Z0. Scrap is left out.
pub fn script(r: &Report) -> Value {
    let mut cmds = Vec::new();
    for p in r.pieces.iter().filter(|p| p.kind != Kind::Scrap) {
        let sketch = format!("{} outline", p.name);
        cmds.push(json!({ "command": "sketch.create", "params": {
            "plane": "XY", "name": sketch
        }}));
        cmds.push(ring(&p.outer));
        cmds.extend(p.holes.iter().map(|h| ring(h)));
        cmds.push(json!({ "command": "sketch.finish", "params": {} }));
        cmds.push(json!({ "command": "solid.extrude", "params": {
            "sketch": sketch, "distance": r4(r.thickness_mm), "direction": "negative",
            "operation": "new", "name": format!("{} plate", p.name), "body_name": p.name
        }}));
    }
    let mut note = format!(
        "What {} cuts from the sheet on {}, made by sheet-sim {}. Make the design with: solidcraft-cli run <this file> --save sheet.sc --out sheet.step.",
        r.program, r.control, r.version
    );
    if r.errors > 0 {
        note.push_str(&format!(
            " The check found {} errors in the program: do not trust this model.",
            r.errors
        ));
    }
    json!({ "note": note, "commands": cmds })
}
