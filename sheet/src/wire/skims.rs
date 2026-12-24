//! The skims against the passes before them: their order, their edge, and the side of the wire.
//! Provenance: our own rules and code.

use gcode_sim::catalog::{f2, f3, tr};
use gcode_sim::issue::Severity;

use super::Pass;
use super::check::{Case, Say};
use super::slits;
use super::stops::around;
use crate::cuts::Cut;
use crate::geom::dist;

fn size(cut: &Cut) -> [f64; 2] {
    let b = around(&cut.pts, 0.0);
    [0, 1].map(|k| b[1][k] - b[0][k])
}

/// The passes `a` and `b` go round the same outline with the same start hole.
pub(super) fn same_outline(c: &Case, a: usize, b: usize) -> bool {
    let (p, q): (&Pass, &Pass) = (&c.wired.passes[a], &c.wired.passes[b]);
    let (s, t) = (size(&c.cuts[a]), size(&c.cuts[b]));
    let near = 2.0 * (p.offset.max(q.offset) + c.cuts[a].kerf);
    p.chain == q.chain && (0..2).all(|k| (s[k] - t[k]).abs() < near)
}

/// A skim with a larger offset than the pass before it.
pub(super) fn order(c: &Case, out: &mut Say) {
    let passes = &c.wired.passes;
    for k in 1..passes.len() {
        let (a, b) = (&passes[k - 1], &passes[k]);
        let both = a.offset > 0.0 && b.offset > 0.0;
        if both && b.offset > a.offset + 1e-9 && same_outline(c, k - 1, k) {
            let text = tr!(
                "sheet.wire.check.skim_order",
                n = k + 1,
                offset = f3(b.offset),
                before = f3(a.offset)
            );
            out.say(Severity::Warning, b.line, "skim-order", text);
        }
    }
    for (k, s) in c.seen.iter().enumerate().filter(|_| c.fits) {
        if let Some(j) = s.across {
            let text = tr!("sheet.wire.check.other_side", n = k + 1, before = j + 1);
            out.say(Severity::Error, passes[k].line, "kerf-wrong-side", text);
        } else if let Some(off) = s.off {
            let text = tr!(
                "sheet.wire.check.other_edge",
                n = k + 1,
                before = off.before + 1,
                way = f2(off.way),
                far = f3(off.far)
            );
            out.say(Severity::Warning, passes[k].line, "skim-order", text);
        }
    }
    for k in 1..passes.len() {
        if c.seen[k].off.is_some() || c.seen[k].across.is_some() {
            continue;
        }
        let cut = &c.cuts[k];
        let new = c.seen[k].taken > 0.3 * cut.length() * cut.kerf;
        if let Some(j) = (0..k).rev().find(|j| new && beside(c, *j, k)) {
            let text = tr!("sheet.wire.check.no_skim", n = k + 1, before = j + 1);
            out.say(Severity::Warning, passes[k].line, "skim-order", text);
        }
    }
}

/// The pass `k` goes round the opening of the pass `j`, or nearly along its contour, from the same
/// start hole.
fn beside(c: &Case, j: usize, k: usize) -> bool {
    let (p, q) = (&c.wired.passes[j], &c.wired.passes[k]);
    if !c.effects[j].parts || dist(p.start, q.start) > c.cuts[k].kerf {
        return false;
    }
    let (a, b) = (around(&c.cuts[j].pts, 0.0), around(&c.cuts[k].pts, 0.0));
    let past = [0, 1].map(|n| [a[0][n] - b[0][n], b[1][n] - a[1][n]]);
    let kerf = c.cuts[k].kerf;
    let round = past.iter().flatten().all(|d| *d > -kerf);
    let near = past.iter().flatten().all(|d| d.abs() < 5.0 * kerf);
    near || round && slits::from_slug(c, j)
}
