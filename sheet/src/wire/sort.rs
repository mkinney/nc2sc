//! Which of the loose pieces is a slug or waste, and which is a part.
//!
//! A start hole is never made in the part, so the piece that it is in is a slug. A path that goes
//! through its opening more than once leaves more slugs: they lie in the same opening, and only
//! passes of the same wire go by them. The largest of the other pieces that a wire goes by is a
//! part (a punch), whatever its offset says, so that an offset on the wrong side is seen. A smaller
//! one can be waste, such as the wedge between a lead-in and a lead-out that a last cut lets go:
//! the offset puts the wire on its side, or, with no offset, most of its outline is leads.
//! Provenance: our own rules and code.

use std::collections::{BTreeMap, BTreeSet};

use super::Wired;
use super::look::{Look, along};
use crate::cuts::Cut;
use crate::field::Field;
use crate::geom::{add, area, inside, left, mul, unit};
use crate::join::Join;
use crate::pieces::{Kind, Piece, name};

/// How the passes go by one piece (mm).
#[derive(Debug, Clone, Default)]
struct Way {
    all: f64,
    /// By the first and the last line of a pass.
    leads: f64,
    /// With an offset: on the wire's side of the programmed path, and on the other.
    named: f64,
    path: f64,
    wires: BTreeSet<usize>,
}

fn ways(l: &mut Look, count: usize, cuts: &[Cut], w: &Wired) -> Vec<Way> {
    let mut out = vec![Way::default(); count];
    for (p, c) in w.passes.iter().zip(cuts) {
        let off = c.kerf / 2.0 + 2.0 * l.f.cell();
        let last = c.by.len().saturating_sub(1);
        for (n, (s, by)) in c.pts.windows(2).zip(&c.by).enumerate() {
            let side = mul(left(unit(s[0], s[1])), off);
            let (points, step) = along(s[0], s[1], off);
            for q in points {
                for (at, sign) in [(add(q, side), 1.0), (add(q, mul(side, -1.0)), -1.0)] {
                    let Some(k) = l.at(at) else { continue };
                    let way = &mut out[k];
                    way.wires.insert(p.thread);
                    way.all += step;
                    if n == 0 || n == last {
                        way.leads += step;
                    } else if by * sign > 0.0 {
                        way.named += step;
                    } else if by * sign < 0.0 {
                        way.path += step;
                    }
                }
            }
        }
    }
    out
}

/// The opening that a piece lies in: the smallest one round it, as the piece and its opening.
fn opening(pieces: &[Piece], of: usize) -> Option<(usize, usize)> {
    let at = pieces[of].outer.first()?;
    let all = pieces.iter().enumerate();
    let holes = all.flat_map(|(k, p)| p.holes.iter().enumerate().map(move |(n, h)| (k, n, h)));
    holes
        .filter(|(k, _, h)| *k != of && inside(*at, h))
        .min_by(|a, b| area(a.2).abs().total_cmp(&area(b.2).abs()))
        .map(|(k, n, _)| (k, n))
}

/// Gives each loose piece its kind and its name.
pub fn sort(f: &Field, join: &mut Join, pieces: &mut [Piece], cuts: &[Cut], w: &Wired) {
    let mut l = Look::new(f, join, pieces);
    let ways = ways(&mut l, pieces.len(), cuts, w);
    let mut slugs = BTreeSet::new();
    for (p, c) in w.passes.iter().zip(cuts).filter(|(p, _)| p.fresh) {
        let ring = l.ring(p.start, c.kerf / 2.0 + 2.0 * f.cell());
        // Before the sorting each loose piece is a part or scrap by how it lies in the others.
        if ring.none() || ring.share(pieces, Kind::Sheet) > 0.2 {
            continue;
        }
        let holed: BTreeSet<_> = ring.pieces().filter_map(|k| opening(pieces, k)).collect();
        let alone = |k: &usize| ways[*k].wires.iter().all(|t| *t == p.thread);
        let same = |k: &usize| opening(pieces, *k).is_some_and(|o| holed.contains(&o));
        slugs.extend(ring.pieces());
        slugs.extend((0..pieces.len()).filter(|k| alone(k) && same(k)));
    }
    let rest: Vec<usize> = (0..pieces.len())
        .filter(|k| pieces[*k].kind != Kind::Sheet && !slugs.contains(k))
        .collect();
    let mut largest: BTreeMap<usize, usize> = BTreeMap::new();
    for &k in &rest {
        for t in &ways[k].wires {
            let best = largest.entry(*t).or_insert(k);
            if pieces[k].area_mm2 > pieces[*best].area_mm2 {
                *best = k;
            }
        }
    }
    let part: BTreeSet<usize> = largest.into_values().collect();
    for &k in rest.iter().filter(|k| !part.contains(k)) {
        let way = &ways[k];
        let offset = way.named + way.path > 0.0;
        if (offset && way.named > way.path) || (!offset && 2.0 * way.leads > way.all) {
            slugs.insert(k);
        }
    }
    for (k, p) in pieces.iter_mut().enumerate() {
        if p.kind != Kind::Sheet {
            p.kind = if slugs.contains(&k) {
                Kind::Scrap
            } else {
                Kind::Part
            };
        }
    }
    name(pieces);
}
