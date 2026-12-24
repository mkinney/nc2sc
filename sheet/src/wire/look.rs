//! What lies beside each pass of the wire, and how much it takes away.
//! Provenance: our own code.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use super::again::{self, Off};
use super::corner::Tip;
use super::marks::Mark;
use super::notch::{self, Notch, Wedge};
use super::{Pass, Rapid, Wired};
use crate::cuts::Cut;
use crate::field::{Field, NEVER};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::join::Join;
use crate::pieces::{Kind, Piece};

const ROUND: usize = 48;

/// The places round a point that are material, and the pieces they are in.
#[derive(Debug, Clone, Default)]
pub struct Ring {
    material: usize,
    of: BTreeMap<usize, usize>,
}

impl Ring {
    /// No material is there.
    pub fn none(&self) -> bool {
        self.material == 0
    }

    pub fn pieces(&self) -> impl Iterator<Item = usize> + '_ {
        self.of.keys().copied()
    }

    /// How much of the material round the point is in pieces of this kind, 0 to 1.
    pub fn share(&self, pieces: &[Piece], kind: Kind) -> f64 {
        let of = self.of.iter().filter(|(p, _)| pieces[**p].kind == kind);
        of.map(|(_, n)| *n).sum::<usize>() as f64 / self.material.max(1) as f64
    }

    /// (Nearly) all the material round the point is in pieces of this kind.
    pub fn within(&self, pieces: &[Piece], kind: Kind) -> bool {
        self.share(pieces, kind) >= 0.8
    }
}

/// What one pass does and passes by.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    /// The way along each piece (mm).
    pub beside: BTreeMap<usize, f64>,
    /// The stretches of the path (from and to, mm) with the piece on one side only: a lead-out in
    /// its own slit has it on both.
    pub runs: BTreeMap<usize, Vec<[f64; 2]>>,
    /// The stretches with one piece on both sides, whatever was cut there before.
    pub slits: Vec<(usize, [f64; 2])>,
    /// Places where the offset puts the wire on the side that falls away, and on the side that
    /// stays.
    pub right: usize,
    pub wrong: usize,
    /// The area that it is the first to take away (mm2).
    pub taken: f64,
    /// Round the place where the wire was threaded, when that place was still solid.
    pub start: Option<Ring>,
    pub end: Ring,
    /// A lead goes past the programmed edge into what you keep.
    pub notch: Option<Notch>,
    /// The inside corners where its contours begin and end.
    pub tips: Vec<Tip>,
    /// Its contour stops this far (mm) before its start.
    pub short: Option<f64>,
    /// A lead goes along what you keep where no contour is: it closes a contour that is not whole.
    pub wedge: Option<Wedge>,
    /// It goes round an earlier contour again, and a stretch of its edge lies beside that one.
    pub off: Option<Off>,
    /// It goes along the edge of this earlier pass with the wire on the other side.
    pub across: Option<usize>,
}

pub(super) struct Look<'a> {
    pub(super) f: &'a Field,
    join: &'a mut Join,
    of: BTreeMap<u32, usize>,
}

impl<'a> Look<'a> {
    pub(super) fn new(f: &'a Field, join: &'a mut Join, pieces: &[Piece]) -> Look<'a> {
        let of = pieces.iter().enumerate().map(|(k, p)| (p.root, k));
        Look {
            f,
            join,
            of: of.collect(),
        }
    }

    pub(super) fn at(&mut self, p: P) -> Option<usize> {
        let n = self.f.nearest(p);
        let root = self.join.piece(self.f, n)?;
        self.of.get(&root).copied()
    }

    /// A pass after the pass `k` took the point away.
    pub(super) fn taken_after(&self, p: P, k: usize) -> bool {
        let (f, n) = (self.f, self.f.nearest(p));
        let at = if f.on_sheet(n) { f.index(n) } else { None };
        let step = at.map(|i| f.first[i]).filter(|s| *s != NEVER);
        step.is_some_and(|s| f.steps[s as usize] as usize > k)
    }

    pub(super) fn ring(&mut self, c: P, r: f64) -> Ring {
        let mut out = Ring::default();
        for k in 0..ROUND {
            let a = TAU * k as f64 / ROUND as f64;
            if let Some(p) = self.at(add(c, [r * a.cos(), r * a.sin()])) {
                out.material += 1;
                *out.of.entry(p).or_default() += 1;
            }
        }
        out
    }
}

/// Points along `a`-`b`, in the middle of steps of at most `longest`; and the length of a step.
pub(super) fn along(a: P, b: P, longest: f64) -> (impl Iterator<Item = P>, f64) {
    let n = (dist(a, b) / longest).ceil().max(1.0) as usize;
    let at = move |i: usize| {
        let f = (i as f64 + 0.5) / n as f64;
        [0, 1].map(|k| a[k] + (b[k] - a[k]) * f)
    };
    ((0..n).map(at), dist(a, b) / n as f64)
}

/// The point is on the workpiece, none of the first `passes` passes has taken it away, and it was
/// in no slug that is out after the first `stops` stops.
pub fn solid(f: &Field, p: P, passes: usize, stops: usize) -> bool {
    let n = f.nearest(p);
    f.on_sheet(n)
        && !f.is_out(n, stops)
        && f.index(n)
            .is_none_or(|i| f.first[i] == NEVER || f.steps[f.first[i] as usize] as usize >= passes)
}

/// How far a rapid goes through solid material (mm).
pub fn blocked(f: &Field, r: &Rapid) -> f64 {
    let (points, step) = along(r.from, r.to, 2.0 * f.cell());
    step * points.filter(|p| solid(f, *p, r.after, r.stops)).count() as f64
}

/// Looks at the workpiece beside each pass, in its last state.
pub fn look(f: &Field, join: &mut Join, pieces: &[Piece], cuts: &[Cut], w: &Wired) -> Vec<Seen> {
    let mut l = Look::new(f, join, pieces);
    let mut taken = vec![0_usize; cuts.len()];
    for s in f.first.iter().filter(|s| **s != NEVER) {
        taken[f.steps[*s as usize] as usize] += 1;
    }
    let first_of = |p: &Pass| w.passes.iter().position(|q| q.thread == p.thread);
    let gap = 2.0 * f.cell();
    let mut out = Vec::with_capacity(cuts.len());
    for (k, (c, p)) in cuts.iter().zip(&w.passes).enumerate() {
        let half = c.kerf / 2.0;
        let mut s = Seen {
            taken: taken[k] as f64 * f.step[0] * f.step[1],
            ..Seen::default()
        };
        let first = first_of(p).unwrap_or(k);
        if solid(f, p.start, first, w.passes[first].stops) {
            s.start = Some(l.ring(p.start, half + gap));
        }
        if let Some(end) = c.pts.last() {
            s.end = l.ring(*end, half + gap);
        }
        let mut at = 0.0;
        for (seg, by) in c.pts.windows(2).zip(&c.by) {
            let n = mul(left(unit(seg[0], seg[1])), half + gap);
            let (points, step) = along(seg[0], seg[1], half.max(f.cell()));
            for q in points {
                at += step;
                let sides = [l.at(add(q, n)), l.at(add(q, mul(n, -1.0)))];
                if let (Some(p), true) = (sides[0], sides[0] == sides[1]) {
                    match s.slits.last_mut() {
                        Some((of, r)) if *of == p && at - step <= r[1] + 1e-6 => r[1] = at,
                        _ => s.slits.push((p, [at - step, at])),
                    }
                }
                for piece in sides.iter().flatten() {
                    *s.beside.entry(*piece).or_default() += step;
                    if sides[0] == sides[1] {
                        continue;
                    }
                    let runs = s.runs.entry(*piece).or_default();
                    match runs.last_mut() {
                        Some(r) if at - step <= r[1] + 1e-6 => r[1] = at,
                        _ => runs.push([at - step, at]),
                    }
                }
                if *by == 0.0 {
                    continue;
                }
                // The side that the offset names, then the side of the programmed path.
                let [l, r] = sides.map(|p| p.map(|p| pieces[p].kind));
                let (named, path) = if *by > 0.0 { (l, r) } else { (r, l) };
                let (part, slug) = (Some(Kind::Part), Some(Kind::Scrap));
                if named == path {
                } else if named == part || path == slug {
                    s.wrong += 1;
                } else if named == slug || path == part {
                    s.right += 1;
                }
            }
        }
        out.push(s);
    }
    let mut from = 0;
    let chains = w.passes.chunk_by(|a, b| a.chain == b.chain);
    let chains: Vec<_> = chains
        .map(|c| {
            from += c.len();
            from - c.len()..from
        })
        .collect();
    let edges = notch::all_edges(cuts, &chains, &w.passes);
    let mut contours = Vec::new();
    for chain in chains {
        contours.extend(notch::find(
            &mut l, cuts, chain, &w.passes, &edges, &mut out,
        ));
    }
    again::compare(&contours, &mut out);
    out
}

/// For each piece, the first stop at which it was loose, and what it was taken for there.
pub fn loose_at(f: &Field, join: &mut Join, pieces: &[Piece]) -> Vec<Option<Mark>> {
    let near = [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)];
    let mut out = Vec::with_capacity(pieces.len());
    for p in pieces {
        let at = p.outer.iter().find_map(|at| {
            let n = f.nearest(*at);
            near.iter().find_map(|d| {
                let m = (n.0 + d.0, n.1 + d.1);
                (join.piece(f, m) == Some(p.root)).then(|| f.mark(m))?
            })
        });
        out.push(at);
    }
    out
}
