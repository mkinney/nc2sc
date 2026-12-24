//! A lead that goes past the programmed edge into what you keep, and a contour that stops short of its
//! start, so that only the leads close it and a wedge stays on the piece. With G41 or G42 the program says where
//! the edge is and on which side of it the wire is, so the leads are compared with the edge itself and
//! not with the grid: a small notch counts too.
//! Provenance: our own rules and code; elementary plane geometry.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::Pass;
use super::again::Contour;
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

/// How a lead closes a contour that is not whole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wedge {
    Lead,
    /// The program stopped between the contour and the cut, and the offset is off: a cut-off.
    CutOff,
}

/// A piece of the wire's path: its pass, its ends, and the offset in force.
#[derive(Clone, Copy)]
pub(super) struct Seg {
    pass: usize,
    a: P,
    b: P,
    by: f64,
    /// In a lead: a stop came between the contour before it and here.
    stopped: bool,
}

/// A piece of the programmed edge, with something to keep along it, and the side of the wire (1 is left).
#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub a: P,
    pub b: P,
    pub side: f64,
}

/// What a contour leaves: its edge, the pieces that you keep, and its smallest offset.
struct Kept {
    edges: Vec<Edge>,
    /// The edge that had something to keep beside it before the later passes.
    then: Vec<Edge>,
    pieces: BTreeSet<usize>,
    by: f64,
}

/// The path of one chain as leads and contours in turn; the line that brings the offset on is a lead.
pub(super) fn runs(cuts: &[Cut], of: Range<usize>, passes: &[Pass]) -> Vec<(bool, Vec<Seg>)> {
    let mut out: Vec<(bool, Vec<Seg>)> = Vec::new();
    let mut on = false;
    // The number of stops before the lead began.
    let mut before = 0;
    // A pass with no known width takes nothing.
    for pass in of.filter(|k| cuts[*k].kerf > 0.0) {
        let cut = &cuts[pass];
        for (n, (w, by)) in cut.pts.windows(2).zip(&cut.by).enumerate() {
            let inside = cut.stops.iter().filter(|s| **s <= n + 1).count();
            let stops = passes[pass].stops + inside;
            let contour = on && *by != 0.0;
            on = *by != 0.0;
            if contour || out.is_empty() {
                before = stops;
            }
            let s = Seg {
                pass,
                a: w[0],
                b: w[1],
                by: *by,
                stopped: stops > before,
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
    // For each line, the pieces at its places on the side away from the wire, and how many of them a
    // later pass took away.
    let mut beside: Vec<(Vec<Option<usize>>, usize, f64)> = Vec::with_capacity(contour.len());
    for s in contour {
        let half = cuts[s.pass].kerf / 2.0;
        let off = half + 2.0 * l.f.cell();
        let wire = mul(left(unit(s.a, s.b)), off * s.by.signum());
        let (points, step) = along(s.a, s.b, half.max(l.f.cell()));
        let (mut own, mut late) = (Vec::new(), 0);
        for q in points {
            if let Some(p) = l.at(add(q, wire)) {
                *ways.entry(p).or_default() -= step;
            }
            let away = l.at(sub(q, wire));
            if let Some(p) = away {
                *ways.entry(p).or_default() += step;
            }
            late += usize::from(l.taken_after(sub(q, wire), s.pass));
            own.push(away);
        }
        beside.push((own, late, step));
    }
    let pieces: BTreeSet<usize> = ways.iter().filter(|w| *w.1 > 0.0).map(|w| *w.0).collect();
    let (mut edges, mut then) = (Vec::new(), Vec::new());
    for (n, (s, (own, late, step))) in contour.iter().zip(beside).enumerate() {
        let long = dist(s.a, s.b);
        let keeps = |p: &Option<usize>| p.is_some_and(|p| pieces.contains(&p));
        let count = own.iter().filter(|p| keeps(p)).count();
        if long > 1e-9 && 2 * (count + late) > own.len() {
            then.push(edge(s));
        }
        let way = step * count as f64;
        let ends = own.iter().position(keeps).zip(own.iter().rposition(keeps));
        let Some((first, last)) = ends.filter(|_| long > 1e-9) else {
            continue;
        };
        if way > 0.5 * long || way > 4.0 * cuts[s.pass].kerf {
            let after = own.len() - 1 - last;
            let past = [first, after].map(|n| n as f64 * step);
            edges.push(within(contour, n, past, step));
        }
    }
    let by = contour.iter().map(|s| s.by.abs()).fold(f64::MAX, f64::min);
    Kept {
        edges,
        then,
        pieces,
        by,
    }
}

/// The edge of the line `n` without what goes past a corner of the contour: `past` is about how long
/// that is at its start and at its end, to within `step`.
fn within(contour: &[Seg], n: usize, past: [f64; 2], step: f64) -> Edge {
    let e = edge(&contour[n]);
    let long = dist(e.a, e.b);
    let u = unit(e.a, e.b);
    let near = 2.0 * step + contour[n].by.abs();
    // The corner is where the edge of another line crosses this one; a lead that meets that line at an
    // angle can hide its last bit.
    let corner = |way: f64| {
        let all = contour.iter().enumerate().filter(|(k, _)| *k != n);
        let ways = all.filter_map(|(_, s)| {
            let o = edge(s);
            let v = unit(o.a, o.b);
            let turn = cross(u, v);
            if turn.abs() < 0.1 {
                return None;
            }
            let at = cross(sub(o.a, e.a), v) / turn;
            let there = seg_dist(add(e.a, mul(u, at)), o.a, o.b) < 1.5 * s.by.abs();
            (there && (at - way).abs() < near).then_some(at)
        });
        let best = ways.min_by(|a, b| (a - way).abs().total_cmp(&(b - way).abs()));
        best.unwrap_or(way).clamp(0.0, long)
    };
    // At its two ends the contour can go past a corner by less than a step.
    let from = if past[0] > 0.0 || n == 0 {
        corner(past[0])
    } else {
        0.0
    };
    let to = if past[1] > 0.0 || n + 1 == contour.len() {
        corner(long - past[1])
    } else {
        long
    };
    let at = |way: f64| add(e.a, mul(u, way));
    Edge {
        a: at(from),
        b: at(to.max(from)),
        side: e.side,
    }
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
            // Beside the end of the other contour, that one says where the wire belongs.
            if far.is_some_and(|f| dist(p, f) < 2.0 * by) {
                continue;
            }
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
pub(super) fn all_edges(cuts: &[Cut], chains: &[Range<usize>], passes: &[Pass]) -> Vec<Edge> {
    let all = chains.iter().flat_map(|of| runs(cuts, of.clone(), passes));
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
/// `None`: it has not. A cut-off with the offset off, after a stop of the program, is `Wedge::CutOff`.
fn wedge(l: &mut Look, lead: &[Seg], of: [Option<&Kept>; 2], cuts: &[Cut]) -> Option<Wedge> {
    let mut ways = [0.0; 2];
    for s in lead {
        let off = usize::from(s.stopped && s.by == 0.0);
        let kerf = cuts[s.pass].kerf;
        let cell = l.f.cell();
        let side = mul(left(unit(s.a, s.b)), kerf / 2.0 + 2.0 * cell);
        let (points, step) = along(s.a, s.b, kerf / 4.0);
        for p in points {
            let far = |k: &&Kept| from_edge(p, &k.edges) > 0.6 * kerf + 3.0 * cell;
            if !of.iter().flatten().all(far) {
                continue;
            }
            let beside = [l.at(add(p, side)), l.at(sub(p, side))];
            let kept = |n: &usize| of.iter().flatten().any(|k| k.pieces.contains(n));
            if beside.iter().flatten().any(kept) {
                ways[off] += step;
            }
        }
    }
    let wide = lead.iter().map(|s| cuts[s.pass].kerf).fold(0.0, f64::max);
    // The way from the contour to the place of the stop can be beside the nib too.
    if ways[1] > wide / 2.0 {
        return Some(Wedge::CutOff);
    }
    (ways[0] > wide / 2.0).then_some(Wedge::Lead)
}

/// Finds the notches of the passes `of`, which follow each other with no rapid, and gives their contours.
pub(super) fn find(
    l: &mut Look,
    cuts: &[Cut],
    of: Range<usize>,
    passes: &[Pass],
    edges: &[Edge],
    seen: &mut [Seen],
) -> Vec<Contour> {
    let runs = runs(cuts, of, passes);
    let mut all: Vec<Option<Kept>> = Vec::with_capacity(runs.len());
    for (contour, list) in &runs {
        if let Some(s) = list.last().filter(|_| *contour)
            && let Some(gap) = short(&passes[s.pass], cuts[s.pass].kerf, edges)
        {
            seen[s.pass].short = Some(gap);
        }
        all.push(contour.then(|| kept(l, list, cuts)));
    }
    // The first lead goes by the nib of a cut-off too: the lead after its contour says which it is.
    let mut way_in: Option<usize> = None;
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
        let open = open.next().is_some();
        let found = if open { wedge(l, lead, of, cuts) } else { None };
        if before.is_none() && found == Some(Wedge::Lead) {
            way_in = Some(first.pass);
        } else {
            let whole = way_in.take().filter(|_| found != Some(Wedge::CutOff));
            let both = [
                whole.map(|k| (k, Wedge::Lead)),
                found.map(|w| (first.pass, w)),
            ];
            for (k, w) in both.into_iter().flatten() {
                // The worse of two in one pass stays.
                if seen[k].wedge != Some(Wedge::Lead) {
                    seen[k].wedge = Some(w);
                }
            }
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
    if let Some(k) = way_in {
        seen[k].wedge = Some(Wedge::Lead);
    }
    let both = runs.iter().zip(all);
    both.filter_map(|((_, list), kept)| {
        let (first, kept) = (list.first()?, kept?);
        Some(Contour {
            pass: first.pass,
            kerf: cuts[first.pass].kerf,
            all: list.iter().map(edge).collect(),
            kept: kept.edges,
            then: kept.then,
        })
    })
    .collect()
}
