//! The SolidCraft command script of a rebuilt part: the stock as a box, one sketch and one cut
//! extrude for each floor, a cylinder for each bore, a cylinder and a cone for each drilled hole,
//! and a feature pattern for equal holes (#30). `solidcraft-cli run <script> --save part.sc --out part.step` makes the design.
//! Provenance: our own code; the commands as SolidCraft 0.58.0 documents them, the patterns as
//! 0.67.0 does.

use crate::catalog::{t, tr};
use serde_json::{Value, json};

use super::holes::Hole;
use super::outline::Piece;
use super::path::P;
use super::patterns::{Layout, Pattern};
use super::{Floor, Kind, Rebuilt};
use crate::Report;
use crate::dexel::Stock;

/// The body of the part in SolidCraft.
pub const BODY: &str = "Part";

/// A cut starts this far over the stock and, when it goes through, ends this far under it (mm).
const CLEAR: f64 = 1.0;

/// To 1e-6 mm: equal corners of two pieces stay equal.
pub(super) fn r6(x: f64) -> f64 {
    let r = (x * 1e6).round() / 1e6;
    if r == 0.0 { 0.0 } else { r }
}

fn pt(p: P) -> Value {
    json!(p.map(r6))
}

/// The sketch commands of one closed outline; lines in a row are one command.
fn ring(pieces: &[Piece]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut chain: Vec<Value> = Vec::new();
    let all_lines = pieces.iter().all(|p| matches!(p, Piece::Line { .. }));
    let flush = |chain: &mut Vec<Value>, out: &mut Vec<Value>| {
        if !chain.is_empty() {
            let points = std::mem::take(chain);
            out.push(json!({ "command": "sketch.line", "params": { "points": points } }));
        }
    };
    for p in pieces {
        match *p {
            Piece::Line { from, to } => {
                if chain.is_empty() {
                    chain.push(pt(from));
                }
                chain.push(pt(to));
            }
            Piece::Arc { from, mid, to, .. } => {
                flush(&mut chain, &mut out);
                out.push(json!({ "command": "sketch.arc.three_point", "params": {
                    "start": pt(from), "through": pt(mid), "end": pt(to)
                }}));
            }
            Piece::Circle { centre, radius } => {
                out.push(json!({ "command": "sketch.circle.center", "params": {
                    "center": pt(centre), "diameter": r6(2.0 * radius)
                }}));
            }
        }
    }
    if all_lines && !chain.is_empty() {
        chain.pop();
        return vec![json!({ "command": "sketch.line", "params": {
            "points": chain, "closed": true
        }})];
    }
    flush(&mut chain, &mut out);
    out
}

fn floor(f: &Floor, name: &str, s: &Stock) -> Vec<Value> {
    let top = r6(s.max[2] + CLEAR);
    let z = if f.through { s.min[2] - CLEAR } else { f.z };
    if let (Kind::Bore, [Piece::Circle { centre, radius }]) = (f.kind, &f.outline[..]) {
        return vec![json!({ "command": "solid.cylinder", "params": {
            "diameter": r6(2.0 * radius), "height": r6(top - z),
            "base": [r6(centre[0]), r6(centre[1]), r6(z)],
            "operation": "cut", "targets": [BODY], "name": name
        }})];
    }
    let sketch = tr!("rebuild.script.sketch", name = name);
    let mut out = vec![json!({ "command": "sketch.create", "params": {
        "plane": "XY", "offset": tr!("rebuild.script.top_mm", top = top), "name": sketch
    }})];
    out.extend(ring(&f.outline));
    out.extend(f.islands.iter().flat_map(|i| ring(i)));
    out.push(json!({ "command": "sketch.finish", "params": {} }));
    let mut params = json!({
        "sketch": sketch, "distance": r6(top - z), "direction": "negative",
        "operation": "cut", "targets": [BODY], "name": name
    });
    // With islands, only the region between the outline and the islands is cut.
    if !f.islands.is_empty() {
        params["profiles"] = json!([{ "point": pt(f.inside) }]);
    }
    out.push(json!({ "command": "solid.extrude", "params": params }));
    out
}

fn hole(h: &Hole, name: &str, s: &Stock) -> Vec<Value> {
    let [x, y] = h.centre.map(r6);
    let top = s.max[2] + CLEAR;
    let under = s.min[2] - CLEAR;
    let mut out = Vec::new();
    if h.shoulder < s.max[2] {
        let z = h.shoulder.max(under);
        out.push(json!({ "command": "solid.cylinder", "params": {
            "diameter": r6(h.diameter), "height": r6(top - z), "base": [x, y, r6(z)],
            "operation": "cut", "targets": [BODY], "name": name
        }}));
    }
    if h.shoulder > s.min[2] {
        out.push(json!({ "command": "solid.cone", "params": {
            "diameter": r6(h.diameter), "top_diameter": 0, "height": r6(h.tip - h.shoulder),
            "base": [x, y, r6(h.shoulder)],
            "operation": "cut", "targets": [BODY], "name": tr!("rebuild.script.point", name = name)
        }}));
    }
    out
}

/// The pattern of the features `of`, which make its first hole.
fn pattern(p: &Pattern, of: &[Value]) -> Value {
    let names: Vec<&Value> = of.iter().map(|c| &c["params"]["name"]).collect();
    let space = |d: P| [d[0], d[1], 0.0];
    let (command, params) = match p.layout {
        Layout::Row {
            dir,
            count,
            spacing,
        } => (
            "solid.pattern.rectangular",
            json!({ "dir1": space(dir), "count1": count, "spacing1": spacing }),
        ),
        Layout::Grid {
            dir,
            count,
            spacing,
            dir2,
            count2,
            spacing2,
        } => (
            "solid.pattern.rectangular",
            json!({
                "dir1": space(dir), "count1": count, "spacing1": spacing,
                "dir2": space(dir2), "count2": count2, "spacing2": spacing2
            }),
        ),
        Layout::Circle { centre, count, .. } => (
            "solid.pattern.circular",
            json!({ "axis": { "origin": space(centre), "dir": [0, 0, 1] }, "count": count }),
        ),
    };
    let mut out = json!({ "command": command, "params": params });
    out["params"]["features"] = json!(names);
    out["params"]["name"] = json!(p.name());
    out
}

/// The whole script: `{"note", "commands"}`.
pub fn script(report: &Report, r: &Rebuilt) -> Value {
    let s = &report.stock_mm;
    let size = [0, 1, 2].map(|k| r6(s.max[k] - s.min[k]));
    let mut cmds = vec![json!({ "command": "solid.box", "params": {
        "length": size[0], "width": size[1], "height": size[2], "corner": s.min.map(r6),
        "body_name": BODY, "name": t("rebuild.script.stock")
    }})];
    for (i, f) in r.floors.iter().enumerate() {
        let name = tr!(
            "rebuild.script.lines",
            kind = f.kind.name(),
            number = i + 1,
            from = f.lines[0],
            to = f.lines[1]
        );
        cmds.extend(floor(f, &name, s));
    }
    for (i, h) in r.holes.iter().enumerate() {
        let of = r.patterns.iter().find(|p| p.holes.contains(&i));
        // A copy is no feature of its own: the pattern after its first hole makes it.
        if of.is_some_and(|p| p.holes.first() != Some(&i)) {
            continue;
        }
        let name = tr!(
            "rebuild.script.hole_line",
            number = i + 1,
            diameter = r6(h.diameter),
            line = h.line
        );
        let made = hole(h, &name, s);
        let copies = of.map(|p| pattern(p, &made));
        cmds.extend(made);
        cmds.extend(copies);
    }
    let mut note = tr!(
        "rebuild.script.camcraftlabs_part_cuts_rebuilt",
        program = report.program,
        control = report.control,
        version = report.version
    );
    if report.errors > 0 {
        note.push_str(&tr!(
            "rebuild.script.simulation_found_errors_program",
            errors = report.errors
        ));
    }
    if !r.matches {
        note.push_str(t("rebuild.script.model_not_whole_cut"));
        note.push_str(&r.check.not_rebuilt.join("; "));
        note.push('.');
    }
    if !r.check.not_compared.is_empty() {
        note.push_str(t("rebuild.script.not_compared_with_simulation"));
        note.push_str(&r.check.not_compared.join("; "));
        note.push('.');
    }
    json!({ "note": note, "commands": cmds })
}
