//! A picture of the cut sheet: the parts, the scrap and the skeleton with the kerf open between
//! them, the path of the middle of the kerf, and the pierces with their cut numbers.
//! Provenance: our own code; SVG 1.1 (W3C).

use std::fmt::Write as _;

use crate::geom::P;
use crate::pieces::Kind;
use crate::{Outcome, Report};

fn fill(k: Kind) -> &'static str {
    match k {
        Kind::Part => "#8fb8de",
        Kind::Scrap => "#d9c9a3",
        Kind::Sheet => "#d5d7da",
    }
}

/// Adds the points as path data; Y goes up in the program and down in an SVG.
fn data(out: &mut String, r: &Report, pts: &[P], closed: bool) {
    for (k, p) in pts.iter().enumerate() {
        let _ = write!(
            out,
            "{}{:.3} {:.3}",
            if k == 0 { "M" } else { "L" },
            p[0] - r.sheet_mm.min[0],
            r.sheet_mm.max[1] - p[1]
        );
    }
    if closed {
        out.push('Z');
    }
}

pub fn svg(o: &Outcome) -> String {
    let r = &o.report;
    let s = &r.sheet_mm;
    let (w, h) = (s.max[0] - s.min[0], s.max[1] - s.min[1]);
    let size = (w.max(h) / 60.0).max(0.5);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.3} {h:.3}\" width=\"{:.0}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n",
        (900.0 * (w / h).min(1.0)).max(100.0)
    );
    for p in &r.pieces {
        let mut d = String::new();
        data(&mut d, r, &p.outer, true);
        for h in &p.holes {
            data(&mut d, r, h, true);
        }
        let _ = writeln!(
            out,
            "<path fill=\"{}\" fill-rule=\"evenodd\" d=\"{d}\"><title>{}</title></path>",
            fill(p.kind),
            p.name
        );
    }
    for (k, c) in o.cuts.iter().enumerate() {
        let mut d = String::new();
        data(&mut d, r, &c.pts, false);
        if c.values.mark {
            let _ = writeln!(
                out,
                "<path class=\"mark\" fill=\"none\" stroke=\"#3d5a80\" stroke-width=\"{:.3}\" d=\"{d}\"/>",
                size / 20.0
            );
            continue;
        }
        let _ = writeln!(
            out,
            "<path fill=\"none\" stroke=\"#c0392b\" stroke-width=\"{:.3}\" d=\"{d}\"/>",
            size / 12.0
        );
        if let Some(p) = c.pts.first() {
            let (x, y) = (p[0] - s.min[0], s.max[1] - p[1]);
            let _ = writeln!(
                out,
                "<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"{:.3}\" fill=\"#c0392b\"/><text x=\"{:.3}\" y=\"{y:.3}\" font-family=\"sans-serif\" font-size=\"{size:.3}\">{}</text>",
                size / 5.0,
                x + size / 3.0,
                k + 1
            );
        }
    }
    out.push_str("</svg>\n");
    out
}
