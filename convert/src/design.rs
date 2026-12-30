//! Writes the SolidCraft design: the cut result as a `mesh_import` body, the toolpath sketches,
//! one timeline group per operation and the design properties, streamed as JSON.
//! The design file format is SolidCraft's (MIT OR Apache-2.0): `crates/doc` `document.rs`
//! (`MeshImport`, `MeshData`, `timeline_groups`) and `metadata.rs`, v0.67, read for its field
//! names, and `format.rs`, v0.67 to v0.71, for its versions. Provenance: our own code.

use std::collections::BTreeMap;

use gcode_sim::catalog::{t, tr};
use gcode_sim::dexel::Dexel;
use gcode_sim::surface::Surface;
use serde_json::Value;

use crate::Refusal;
use crate::json::Writer;
use crate::limits::QUANT_MM;
use crate::shown_path::ShownPath;
use crate::toolpath::{Ids, Operation, write_operation};

/// The design file format written: the newest that SolidCraft 0.67.0 reads, so it has nothing to
/// update there. 0.67.1 and 0.68 write 96 or later, 0.70 writes 99 and 0.71 writes 100: each brings
/// this design up to its own on opening, in the memory that `budget.rs` counts. Since 0.3.0 the
/// plugin takes 0.77.0 and later (#233); the format stays as it was, as does that of the web page's
/// design. The changes of 95 are not about anything that we write.
pub const FORMAT: &str = "solidcraft/95";
/// The name of the cut result's body and feature, as an id of the catalog.
pub const BODY: &str = "convert.design.machined_stock";
/// The colour of the cut result (aluminium grey), red, green, blue from 0 to 1.
const STOCK_RGB: [f64; 3] = [0.66, 0.67, 0.7];

/// What the design holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub features: usize,
    pub groups: usize,
    pub sketches: usize,
    pub triangles: u64,
    pub bytes: u64,
}

/// Everything the design is made from.
pub struct Parts<'a> {
    pub file_name: &'a str,
    pub dexel: &'a Dexel,
    pub path: &'a ShownPath,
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

/// Hands `each` to `run`, which calls it for every item; after an error the rest is skipped.
fn stream<T>(
    run: impl FnOnce(&mut dyn FnMut(T)),
    mut each: impl FnMut(T) -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    let mut done = Ok(());
    run(&mut |item| {
        if done.is_ok() {
            done = each(item);
        }
    });
    done
}

/// The cut result: one closed mesh, its points and triangles streamed from the dexel grid.
fn write_mesh(w: &mut Writer<'_>, p: &Parts<'_>) -> Result<u64, Refusal> {
    w.raw("{\"id\":1,\"name\":")?;
    w.string(t(BODY))?;
    w.raw(",\"suppressed\":false,\"body_names\":[")?;
    w.string(t(BODY))?;
    w.raw("],\"type\":\"mesh_import\",\"file\":")?;
    w.string(p.file_name)?;
    w.raw(",\"meshes\":[{\"name\":")?;
    w.string(t(BODY))?;
    w.raw(",\"positions\":[")?;
    let surface = Surface::new(p.dexel, QUANT_MM);
    let mut lead = "";
    stream(
        |out| surface.each_point(out),
        |v: [f64; 3]| {
            for c in v {
                w.raw(lead)?;
                w.num(c)?;
                lead = ",";
            }
            Ok(())
        },
    )?;
    cancelled(w)?;
    w.raw("],\"triangles\":[")?;
    let mut triangles = 0u64;
    let mut lead = "";
    stream(
        |out| surface.each_triangle(out),
        |t: [u32; 3]| {
            for i in t {
                w.raw(lead)?;
                w.int(i.into())?;
                lead = ",";
            }
            triangles += 1;
            Ok(())
        },
    )?;
    let [r, g, b] = STOCK_RGB;
    w.raw(&format!("],\"color\":[{r},{g},{b}]}}]}}"))?;
    Ok(triangles)
}

/// The group of operation `op` (number `index`): its name, with the tool.
fn group_name(index: usize, op: &Operation, tools: &BTreeMap<u32, String>) -> String {
    match op.tool {
        Some(t) => match tools.get(&t) {
            Some(shape) => format!("{index}. {} ({shape})", op.name),
            None => tr!(
                "convert.design.no_shape",
                index = index,
                op = op.name,
                tool = t
            ),
        },
        None => format!("{index}. {}", op.name),
    }
}

/// Writes the whole design to the host; returns what it holds.
pub fn write(mut w: Writer<'_>, p: &Parts<'_>) -> Result<Written, Refusal> {
    w.raw("{\"format\":")?;
    w.string(FORMAT)?;
    w.raw(",\"name\":\"\",\"units\":\"mm\",\"params\":[],\"features\":[")?;
    w.progress(0.6, t("convert.design.writing_cut_result"));
    let triangles = write_mesh(&mut w, p)?;
    cancelled(&mut w)?;
    w.progress(0.8, t("convert.design.writing_toolpath"));
    let mut ids = Ids { next: 2 };
    let mut colours: BTreeMap<Option<u32>, usize> = BTreeMap::new();
    let mut groups = Vec::new();
    for (k, op) in p.ops.iter().enumerate() {
        let n = colours.len();
        let colour = *colours.entry(op.tool).or_insert(n);
        let made = write_operation(&mut w, &mut ids, p.path, op, k, colour)?;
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
        triangles,
        bytes,
    })
}
