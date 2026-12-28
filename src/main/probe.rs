//! What `--probe` prints.
//! Provenance: our own code.

use gcode_sim::Outcome;
use gcode_sim::catalog::{f4, tr};

/// What `--probe` prints of one place.
pub fn probe(out: &Outcome, &[x, y]: &[f64; 2]) -> String {
    let d = &out.dexel;
    let (i, j) = (((x - d.x0) / d.cell).floor(), ((y - d.y0) / d.cell).floor());
    if i < 0.0 || j < 0.0 || i as usize >= d.nx || j as usize >= d.ny {
        return tr!("main.probe_outside_stock", x = x, y = y);
    }
    let k = j as usize * d.nx + i as usize;
    let dev = out
        .deviation
        .as_ref()
        .and_then(|v| v.field.get(k))
        .map_or(String::new(), |v| tr!("main.deviation", by = f4(v)));
    tr!(
        "main.probe_top_last_cut",
        x = x,
        y = y,
        z = f4(d.h[k]),
        line = d.line[k],
        deviation = dev
    )
}
