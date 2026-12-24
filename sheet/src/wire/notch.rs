//! A lead that goes past the programmed edge into what you keep, and a contour that stops short of its
//! start, so that only the leads close it and a wedge stays on the piece. With G41 or G42 the program says where
//! the edge is and on which side of it the wire is, so the leads are compared with the edge itself and
//! not with the grid: a small notch counts too.
//! Provenance: our own rules and code; elementary plane geometry.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::Pass;
use super::look::{Look, Seen, along};
use crate::cuts::Cut;
use crate::geom::{P, add, cross, dist, left, mul, seg_dist, sub, unit};

/// A lead that goes less than this (mm) past the edge is none: arcs are chords here.
const SMALL: f64 = 0.02;

/// What a lead takes from what you keep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notch {
    /// How far the kerf goes past the programmed edge (mm).
    pub depth: f64,
    /// The middle of the wire goes past the edge too, and the wire comes back.
    pub sure: bool,
}

/// A piece of the wire's path: its pass, its ends, and the offset in force.
#[derive(Clone, Copy)]
pub(super) struct Seg {
    pass: usize,
    a: P,
    b: P,
    by: f64,
}

/// A piece of the programmed edge, with something to keep along it, and the side of the wire (1 is left).
pub(super) struct Edge {
    a: P,
    b: P,
    side: f64,
}

/// What a contour leaves: its edge, the pieces that you keep, and its smallest offset.
struct Kept {
    edges: Vec<Edge>,
    pieces: BTreeSet<usize>,
    by: f64,
}

/// The path of one chain as leads and contours in turn; the line that brings the offset on is a lead.
pub(super) fn runs(cuts: &[Cut], of: Range<usize>) -> Vec<(bool, Vec<Seg>)> {
    let mut out: Vec<(bool, Vec<Seg>)> = Vec::new();
    let mut on = false;
    // A pass with no known width takes nothing.
    for pass in of.filter(|k| cuts[*k].kerf > 0.0) {
        let cut = &cuts[pass];
        for (w, by) in cut.pts.windows(2).zip(&cut.by) {
            let contour = on && *by != 0.0;
            on = *by != 0.0;
            let s = Seg {
                pass,
                a: w[0],
                b: w[1],
                by: *by,
            };
            match out.last_mut() {
                Some((c, list)) if *c == contour => list.push(s),
                _ => out.push((contour, vec![s])),
            }
        }
    }
    out
}

/// How far `p` is from the edge, below zero past it, on the side that you keep.
fn from_edge(p: P, edges: &[Edge]) -> f64 {
    // The nearest edge; where two are as near, the one that `p` is beside and not in line with.
    let mut best = (f64::MAX, 0.0_f64);
    for e in edges {
        let d = seg_dist(p, e.a, e.b);
        if d > best.0 + 1e-6 {
            continue;
        }
        let beside = cross(unit(e.a, e.b), sub(p, e.a)) * e.side;
        if d < best.0 - 1e-6 || beside.abs() > best.1.abs() {
            best = (d, beside);
        }
    }
    if best.1 < 0.0 { -best.0 } else { best.0 }
}

/// The pieces that lie along the contour on the side away from the wire are what you keep. The path
/// has its offset on in some leads too: no such piece is beside those, so they give no edge.
fn kept(l: &mut Look, contour: &[Seg], cuts: &[Cut]) -> Kept {
    let mut ways: BTreeMap<usize, f64> = BTreeMap::new();
    let mut beside: Vec<BTreeMap<usize, f64>> = Vec::with_capacity(contour.len());
    for s in contour {
        let half = cuts[s.pass].kerf / 2.0;
        let off = half + 2.0 * l.f.cell();
        let wire = mul(left(unit(s.a, s.b)), off * s.by.signum());
        let (points, step) = along(s.a, s.b, half.max(l.f.cell()));
        let mut own: BTreeMap<usize, f64> = BTreeMap::new();
        for q in points {
            if let Some(p) = l.at(add(q, wire)) {
                *ways.entry(p).or_default() -= step;
            }
            if let Some(p) = l.at(sub(q, wire)) {
                *ways.entry(p).or_default() += step;
                *own.entry(p).or_default() += step;
            }
        }
        beside.push(own);
    }
    let pieces: BTreeSet<usize> = ways.iter().filter(|w| *w.1 > 0.0).map(|w| *w.0).collect();
    let mut edges = Vec::new();
    for (s, own) in contour.iter().zip(beside) {
        let long = dist(s.a, s.b);
        let way: f64 = own
            .iter()
            .filter(|w| pieces.contains(w.0))
            .map(|w| w.1)
            .sum();
        if long > 1e-9 && way > 0.5 * long {
            edges.push(edge(s));
        }
    }
    let by = contour.iter().map(|s| s.by.abs()).fold(f64::MAX, f64::min);
    Kept { edges, pieces, by }
}

/// The worst place of a lead beside one of its contours, and its pass. `far` is the end of the lead
/// that is not at the contour, when another contour is there. The middle of the wire can be `by` from
/// the edge.
fn worst(
    l: &mut Look,
    lead: &[Seg],
    k: &Kept,
    cuts: &[Cut],
    far: Option<P>,
    by: f64,
) -> Option<(usize, Notch)> {
    if k.edges.is_empty() {
        return None;
    }
    // The wire goes on to a contour that lies past this edge: that can be wanted.
    let on = far.is_some_and(|p| from_edge(p, &k.edges) < -SMALL);
    let mut out: Option<(usize, Notch)> = None;
    for s in lead {
        let kerf = cuts[s.pass].kerf;
        let room = by.min(kerf / 2.0);
        let (points, _) = along(s.a, s.b, kerf / 4.0);
        for p in points.chain([s.a, s.b]) {
            let to = from_edge(p, &k.edges);
            let depth = room - to;
            if depth <= SMALL || out.is_some_and(|(_, n)| n.depth >= depth) {
                continue;
            }
            let ring = l.ring(p, kerf / 2.0 + 2.0 * l.f.cell());
            if ring.pieces().any(|p| k.pieces.contains(&p)) {
                let sure = to < -SMALL && !on;
                out = Some((s.pass, Notch { depth, sure }));
            }
        }
    }
    out
}

/// The programmed edge along a piece of a contour.
fn edge(s: &Seg) -> Edge {
    let back = mul(left(unit(s.a, s.b)), -s.by);
    Edge {
        a: add(s.a, back),
        b: add(s.b, back),
        side: s.by.signum(),
    }
}

/// The edges of all contours of the program.
pub(super) fn all_edges(cuts: &[Cut], chains: &[Range<usize>]) -> Vec<Edge> {
    let all = chains.iter().flat_map(|of| runs(cuts, of.clone()));
    let contours = all.filter(|r| r.0).flat_map(|r| r.1);
    contours
        .filter(|s| dist(s.a, s.b) > 1e-9)
        .map(|s| edge(&s))
        .collect()
}

/// The contour stops a little before its start, and no contour of the program cuts there: how far
/// apart its ends are (mm).
fn short(pass: &Pass, kerf: f64, all: &[Edge]) -> Option<f64> {
    let [end, start] = pass.open?;
    let gap = dist(end, start);
    let middle = [0, 1].map(|k| (end[k] + start[k]) / 2.0);
    let there = || all.iter().any(|e| seg_dist(middle, e.a, e.b) < SMALL);
    (gap < 2.0 * kerf && !there()).then_some(gap)
}

/// Away from the edge of each of its contours, the lead still has the piece that you keep beside it.
fn wedge(l: &mut Look, lead: &[Seg], of: [Option<&Kept>; 2], cuts: &[Cut]) -> bool {
    let mut way = 0.0;
    for s in lead {
        let kerf = cuts[s.pass].kerf;
        let cell = l.f.cell();
        let off = mul(left(unit(s.a, s.b)), kerf / 2.0 + 2.0 * cell);
        let (points, step) = along(s.a, s.b, kerf / 4.0);
        for p in points {
            let far = |k: &&Kept| from_edge(p, &k.edges) > 0.6 * kerf + 3.0 * cell;
            if !of.iter().flatten().all(far) {
                continue;
            }
            let beside = [l.at(add(p, off)), l.at(sub(p, off))];
            let kept = |n: &usize| of.iter().flatten().any(|k| k.pieces.contains(n));
            if beside.iter().flatten().any(kept) {
                way += step;
            }
        }
        if way > kerf / 2.0 {
            return true;
        }
    }
    false
}

/// Finds the notches of the passes `of`, which follow each other with no rapid.
pub(super) fn find(
    l: &mut Look,
    cuts: &[Cut],
    of: Range<usize>,
    passes: &[Pass],
    edges: &[Edge],
    seen: &mut [Seen],
) {
    let runs = runs(cuts, of);
    let mut all: Vec<Option<Kept>> = Vec::with_capacity(runs.len());
    for (contour, list) in &runs {
        if let Some(s) = list.last().filter(|_| *contour)
            && let Some(gap) = short(&passes[s.pass], cuts[s.pass].kerf, edges)
        {
            seen[s.pass].short = Some(gap);
        }
        all.push(contour.then(|| kept(l, list, cuts)));
    }
    for (n, (_, lead)) in runs.iter().enumerate().filter(|(_, r)| !r.0) {
        let before = n.checked_sub(1).and_then(|n| all[n].as_ref());
        let after = all.get(n + 1).and_then(Option::as_ref);
        let (Some(first), Some(last)) = (lead.first(), lead.last()) else {
            continue;
        };
        let start = before.map(|_| first.a);
        let end = after.map(|_| last.b);
        // A lead between a rough pass and its skim ends at the skim's own offset.
        let of = [before, after];
        if of.iter().all(Option::is_none) {
            continue;
        }
        let sides = [n.checked_sub(1), Some(n + 1)];
        let beside = sides
            .iter()
            .flatten()
            .filter_map(|n| runs.get(*n)?.1.first());
        let mut open = beside.filter(|s| passes[s.pass].open.is_some());
        if open.next().is_some() && wedge(l, lead, of, cuts) {
            seen[first.pass].wedge = true;
        }
        let by = of.iter().flatten().map(|k| k.by).fold(f64::MAX, f64::min);
        for (contour, far) in of.into_iter().zip([end, start]) {
            let Some(contour) = contour else { continue };
            let Some((pass, notch)) = worst(l, lead, contour, cuts, far, by) else {
                continue;
            };
            let has = &mut seen[pass].notch;
            if has.is_none_or(|h| (notch.sure, notch.depth) > (h.sure, h.depth)) {
                *has = Some(notch);
            }
        }
    }
}
