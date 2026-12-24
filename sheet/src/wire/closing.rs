//! Where a contour is really closed. A piece comes free where the kerf first meets an older slit. When
//! the lead lies at a small angle to the contour that is before the wire is back on its old path, and
//! what it takes on the way there is the last sliver of the contour's own kerf, not a cut on.
//! Provenance: our own rules and code; elementary plane geometry.

use super::stops::around;
use crate::cuts::Cut;
use crate::geom::{P, dist, seg_dist};
use crate::join::Effect;

/// The way on is looked at for this many kerfs: enough for an angle of 3 degrees.
const REACH: f64 = 20.0;

/// The point at a place of the path (mm).
pub(super) fn point(cut: &Cut, way: f64) -> Option<P> {
    let mut from = 0.0;
    for w in cut.pts.windows(2) {
        let long = dist(w[0], w[1]);
        if way <= from + long && long > 0.0 {
            let f = ((way - from) / long).max(0.0);
            return Some([0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * f));
        }
        from += long;
    }
    cut.pts.last().copied()
}

/// The place where the wire is back on an older path, or leaves it, after a piece came free at `at`
/// in the cut number `k`.
fn closed_at(cuts: &[Cut], boxes: &[[P; 2]], k: usize, at: f64, cell: f64) -> f64 {
    let cut = &cuts[k];
    let reach = REACH * cut.kerf;
    let Some(p) = point(cut, at) else { return at };
    // The older slits near the place, with the distance at which the two kerfs touch.
    let mut old: Vec<(P, P, f64)> = Vec::new();
    for (c, b) in cuts[..k].iter().zip(boxes) {
        if (0..2).all(|n| p[n] >= b[0][n] - reach && p[n] <= b[1][n] + reach) {
            let touch = (c.kerf + cut.kerf) / 2.0;
            let near = c.pts.windows(2).filter(|w| seg_dist(p, w[0], w[1]) < reach);
            old.extend(near.map(|w| (w[0], w[1], touch)));
        }
    }
    let mut way = 0.0;
    for w in cut.pts.windows(2) {
        way += dist(w[0], w[1]);
        if way > at - 2.0 * cut.kerf {
            break;
        }
        if seg_dist(p, w[0], w[1]) < reach {
            old.push((w[0], w[1], cut.kerf));
        }
    }
    let end = cut.length().min(at + reach);
    let step = cell.max(cut.kerf / 20.0);
    let mut way = at;
    while way < end {
        let Some(q) = point(cut, way) else { break };
        let near = old.iter().map(|(a, b, touch)| {
            let d = seg_dist(q, *a, *b);
            (d - touch, d)
        });
        let (apart, d) = near.fold((f64::MAX, f64::MAX), |m, n| (m.0.min(n.0), m.1.min(n.1)));
        if d <= cell || apart > 2.0 * cell {
            return way;
        }
        way += step;
    }
    end
}

/// Moves each place where a piece came free to the place where the contour is closed, and counts a cut
/// in the loose part from there on. `sliver` is the number of points under which a piece is dust.
pub fn settle(effects: &mut [Effect], cuts: &[Cut], cell: f64, sliver: u32) {
    let boxes: Vec<[P; 2]> = cuts.iter().map(|c| around(&c.pts, 0.0)).collect();
    for (k, e) in effects.iter_mut().enumerate() {
        let stops: Vec<f64> = cuts[k].stops.iter().map(|n| cuts[k].way(*n)).collect();
        let mut gaps: Vec<[f64; 2]> = Vec::with_capacity(e.releases.len());
        for (at, _) in &mut e.releases {
            // A stop in between counts from its own place.
            let next = stops.iter().copied().filter(|s| *s >= *at);
            let next = next.fold(f64::MAX, f64::min);
            let to = closed_at(cuts, &boxes, k, *at, cell).min(next);
            gaps.push([*at, to]);
            *at = to;
        }
        let own = |held: bool| -> u32 {
            let of = e.own.iter().filter(|(_, _, h)| *h == held);
            let on = of.filter(|(at, _, _)| !gaps.iter().any(|g| *at >= g[0] - 1e-6 && *at < g[1]));
            on.map(|(_, n, _)| *n).sum()
        };
        let (free, held) = (own(false), own(true));
        e.in_own = free >= sliver;
        e.in_own_held = held >= sliver;
    }
}
