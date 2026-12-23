//! What a pass does after a piece came free in it: a second lap along the piece, or a cut on in
//! solid material. The limits are our own: docs/decisions/28-wire-edm.md.
//! Provenance: our own rules and code.

use gcode_sim::catalog::{f2, tr};
use gcode_sim::issue::Severity;

use super::check::{Case, Say};
use crate::cuts::Cut;
use crate::geom::{cross, dist, dot, unit};
use crate::pieces::Kind;

/// A turn larger than this (radians) is a corner; an arc is many small turns.
const CORNER: f64 = 0.35;

/// How much of the stretches lies between two places of the path (mm).
fn between(runs: &[[f64; 2]], from: f64, to: f64) -> f64 {
    let of = runs.iter().map(|r| r[1].min(to) - r[0].max(from));
    of.filter(|w| *w > 0.0).sum()
}

/// Where the lead-out can begin (mm): after the last two corners, such as an arc and a line.
fn lead_out(cut: &Cut) -> f64 {
    let mut corners = 0;
    for n in (1..cut.pts.len().saturating_sub(1)).rev() {
        let (a, b, c) = (cut.pts[n - 1], cut.pts[n], cut.pts[n + 1]);
        let (u, v) = (unit(a, b), unit(b, c));
        if cross(u, v).atan2(dot(u, v)).abs() > CORNER {
            corners += 1;
            if corners == 2 {
                return cut.way(n + 1);
            }
        }
    }
    0.0
}

/// Tells of a second lap along a part. True when the pass goes on with a loose piece beside it and
/// no stop, so that the piece can drop on the wire.
pub(super) fn goes_on(c: &Case, k: usize, out: &mut Say) -> bool {
    let (cut, e) = (&c.cuts[k], &c.effects[k]);
    if e.releases.is_empty() {
        return false;
    }
    let end = cut.length();
    let stops: Vec<f64> = cut.stops.iter().map(|n| cut.way(*n)).collect();
    let lead = lead_out(cut);
    let mut on = false;
    for (at, root) in &e.releases {
        // The piece comes free a little before the wire is at the place where the path closes.
        let stop = stops.iter().copied().find(|s| *s >= *at);
        let to = stop.unwrap_or(end);
        on |= between(&e.solid, *at, to.min(lead)) > 2.0 * cut.kerf;
        let Some(n) = root.and_then(|r| c.pieces.iter().position(|p| p.root == r)) else {
            continue;
        };
        let (p, none) = (&c.pieces[n], Vec::new());
        let runs = c.seen[k].runs.get(&n).unwrap_or(&none);
        let round: f64 = p.outer.windows(2).map(|w| dist(w[0], w[1])).sum();
        let (soon, late) = (between(runs, *at, to), between(runs, to, end));
        let lap = |way: f64| way > (round / 4.0).max(4.0 * cut.kerf);
        if p.kind != Kind::Part {
            // A slug is waste, and the lead-out goes back along it: no word about a short way.
            on |= lap(soon);
            continue;
        }
        if lap(soon) {
            let text = tr!(
                "sheet.wire.check.second_lap",
                n = k + 1,
                way = f2(soon),
                piece = p.name
            );
            out.say(Severity::Error, cut.lines[0], "cut-after-drop", text);
            on = true;
            continue;
        } else if lap(late) {
            let text = tr!(
                "sheet.wire.check.second_lap_after_stop",
                n = k + 1,
                way = f2(late),
                piece = p.name
            );
            out.say(Severity::Warning, cut.lines[0], "cut-after-drop", text);
            continue;
        }
        if soon > 4.0 * cut.kerf {
            let text = tr!(
                "sheet.wire.check.overlap",
                n = k + 1,
                way = f2(soon),
                piece = p.name
            );
            out.say(Severity::Note, cut.lines[1], "overlap", text);
        }
    }
    on
}
