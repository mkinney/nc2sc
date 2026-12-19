//! Writes the SolidCraft design: the cut result as a `mesh_import` body, the toolpath sketches,
//! one timeline group per operation and the design properties, streamed as JSON.
//! The design file format is SolidCraft's (MIT OR Apache-2.0): `crates/doc` `document.rs`
//! (`MeshImport`, `MeshData`, `timeline_groups`) and `metadata.rs`, v0.67, read for its field
//! names only. Provenance: our own code.

use std::collections::BTreeMap;

use gcode_sim::dexel::Dexel;
use gcode_sim::interp::Program;
use gcode_sim::mesh;
use serde_json::Value;

use crate::Refusal;
use crate::json::Writer;
use crate::limits::QUANT_MM;
use crate::toolpath::{Ids, Operation, write_operation};

/// The design file format written: SolidCraft 0.67.0 reads up to 95 and 0.67.1 up to 96, and
/// both bring a design of 94 up to date on reading. A later SolidCraft reads it too.
pub const FORMAT: &str = "solidcraft/94";
/// The name of the cut result's body and feature.
pub const BODY: &str = "Machined stock";
/// The colour of the cut result (aluminium grey), red, green, blue from 0 to 1.
const STOCK_RGB: [f64; 3] = [0.66, 0.67, 0.7];

/// What the design holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub features: usize,
    pub groups: usize,
    pub sketches: usize,
    pub quads: u64,
    pub bytes: u64,
}

/// Everything the design is made from.
pub struct Parts<'a> {
    pub file_name: &'a str,
    pub dexel: &'a Dexel,
    pub prog: &'a Program,
    pub ops: &'a [Operation],
    /// The tool shapes, for the group names (`T3 flat 10 mm`).
    pub tool_names: &'a BTreeMap<u32, String>,
    pub metadata: &'a Value,
}

fn cancelled(w: &mut Writer<'_>) -> Result<(), Refusal> {
    if w.cancelled() {
        return Err(Refusal::Cancelled);
    }
    Ok(())
}

/// The cut result: one mesh, its quads streamed from the dexel grid.
fn write_mesh(w: &mut Writer<'_>, p: &Parts<'_>) -> Result<u64, Refusal> {
    w.raw("{\"id\":1,\"name\":")?;
    w.string(BODY)?;
    w.raw(",\"suppressed\":false,\"body_names\":[")?;
    w.string(BODY)?;
    w.raw("],\"type\":\"mesh_import\",\"file\":")?;
    w.string(p.file_name)?;
    w.raw(",\"meshes\":[{\"name\":")?;
    w.string(BODY)?;
    w.raw(",\"positions\":[")?;
    let mut quads = 0u64;
    let mut failed = None;
    mesh::part_quads(p.dexel, QUANT_MM, |q| {
        if failed.is_some() {
            return;
        }
        let mut put = || -> Result<(), Refusal> {
            for (k, v) in q.iter().enumerate() {
                let lead = if quads == 0 && k == 0 { "" } else { "," };
                w.raw(lead)?;
                w.num(v[0])?;
                w.raw(",")?;
                w.num(v[1])?;
                w.raw(",")?;
                w.num(v[2])?;
            }
            Ok(())
        };
        match put() {
            Ok(()) => quads += 1,
            Err(e) => failed = Some(e),
        }
    });
    if let Some(e) = failed {
        return Err(e);
    }
    cancelled(w)?;
    w.raw("],\"triangles\":[")?;
    for q in 0..quads {
        let b = q * 4;
        w.raw(if q == 0 { "" } else { "," })?;
        for (k, i) in [b, b + 1, b + 2, b, b + 2, b + 3].into_iter().enumerate() {
            if k > 0 {
                w.raw(",")?;
            }
            w.int(i)?;
        }
    }
    let [r, g, b] = STOCK_RGB;
    w.raw(&format!("],\"color\":[{r},{g},{b}]}}]}}"))?;
    Ok(quads)
}

/// The group of operation `op` (number `index`): its name, with the tool.
fn group_name(index: usize, op: &Operation, tools: &BTreeMap<u32, String>) -> String {
    match op.tool {
        Some(t) => match tools.get(&t) {
            Some(shape) => format!("{index}. {} ({shape})", op.name),
            None => format!("{index}. {} (T{t}, no shape)", op.name),
        },
        None => format!("{index}. {}", op.name),
    }
}

/// Writes the whole design to the host; returns what it holds.
pub fn write(mut w: Writer<'_>, p: &Parts<'_>) -> Result<Written, Refusal> {
    w.raw("{\"format\":")?;
    w.string(FORMAT)?;
    w.raw(",\"name\":\"\",\"units\":\"mm\",\"params\":[],\"features\":[")?;
    w.progress(0.6, "Writing the cut result");
    let quads = write_mesh(&mut w, p)?;
    cancelled(&mut w)?;
    w.progress(0.8, "Writing the toolpath");
    let mut ids = Ids { next: 2 };
    let mut colours: BTreeMap<Option<u32>, usize> = BTreeMap::new();
    let mut groups = Vec::new();
    for (k, op) in p.ops.iter().enumerate() {
        let n = colours.len();
        let colour = *colours.entry(op.tool).or_insert(n);
        let top = p.dexel.top;
        let made = write_operation(&mut w, &mut ids, &p.prog.moves, op, k + 1, colour, top)?;
        if !made.is_empty() {
            groups.push((group_name(k + 1, op, p.tool_names), made));
        }
        cancelled(&mut w)?;
    }
    let sketches = groups.iter().map(|(_, f)| f.len()).sum();
    let features = (ids.next - 1) as usize;
    w.raw("],\"timeline_groups\":[")?;
    for (k, (name, made)) in groups.iter().enumerate() {
        w.raw(if k == 0 { "{\"id\":" } else { ",{\"id\":" })?;
        w.int(ids.take())?;
        w.raw(",\"name\":")?;
        w.string(name)?;
        w.raw(",\"parent\":null,\"features\":[")?;
        for (i, id) in made.iter().enumerate() {
            w.raw(if i == 0 { "" } else { "," })?;
            w.int(*id)?;
        }
        w.raw("]}")?;
    }
    w.raw("],\"metadata\":")?;
    w.value(p.metadata)?;
    w.raw(",\"next_id\":")?;
    w.int(ids.next)?;
    w.raw("}")?;
    let bytes = w.finish()?;
    Ok(Written {
        features,
        groups: groups.len(),
        sketches,
        quads,
        bytes,
    })
}
