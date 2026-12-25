//! The metal beside each cut, read from the last state of the sheet: round its pierce and its end, along
//! its path, and at the places where the path comes back near itself. The rules are in checks.rs.
//! Provenance: our own code, elementary geometry.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::cuts::Cut;
use crate::field::Field;
use crate::gap::{Metal, bridge, scrap_stays};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece};
use crate::scrap::Scrap;
use crate::trail::{Return, Trail};

/// What lies beside one cut, read from the last state of the sheet.
#[derive(Debug, Clone, Default)]
pub struct Beside {
    /// Round the pierce, just outside of its hole, and one kerf from its centre.
    pub pierce: Around,
    pub near_pierce: Around,
    pub end: Around,
    /// Places where the kerf offset puts the kerf on a part with no part on its other side, and
    /// the reverse.
    pub wrong_side: usize,
    pub right_side: usize,
    /// A bridge that still holds what is inside of the path; a gap that `--tabs` allows is none.
    pub bridge: Option<Return>,
    /// What the cut leaves in the notch of a part that came out.
    pub scrap: Option<Scrap>,
    /// The width of a bridge that can be a missed end or a shape on purpose.
    pub doubt: Option<f64>,
    /// The way (mm) that the cut goes with one part on both of its sides.
    pub through: f64,
}

/// How many of the [`ROUND`] places round a point lie on a part, and the part met most.
#[derive(Debug, Clone, Default)]
pub struct Around {
    pub part: usize,
    pub name: String,
}

const ROUND: usize = 48;

impl Around {
    /// The point is the end of a slot in a part: the slot itself is a quarter of the round, the
    /// part is the rest. On the edge of a part, at most half of it is the part.
    pub(crate) fn in_part(&self) -> bool {
        self.part * 10 > ROUND * 6
    }
}

struct Look<'a> {
    f: &'a Field,
    join: &'a mut Join,
    of: BTreeMap<u32, &'a Piece>,
}

impl Look<'_> {
    fn at(&mut self, p: P) -> Option<&Piece> {
        let n = self.f.nearest(p);
        let root = self.join.piece(self.f, n)?;
        self.of.get(&root).copied()
    }

    fn around(&mut self, c: P, r: f64) -> Around {
        let mut out = Around::default();
        let mut names: BTreeMap<String, usize> = BTreeMap::new();
        for k in 0..ROUND {
            let t = TAU * k as f64 / ROUND as f64;
            let Some(p) = self.at(add(c, [r * t.cos(), r * t.sin()])) else {
                continue;
            };
            if p.kind == Kind::Part {
                out.part += 1;
                *names.entry(p.name.clone()).or_default() += 1;
            }
        }
        if let Some((n, _)) = names.into_iter().max_by_key(|(_, c)| *c) {
            out.name = n;
        }
        out
    }

    /// The way of the cut with the same part on both sides, in steps of a kerf at most.
    fn through(&mut self, c: &Cut, off: f64) -> f64 {
        let mut way = 0.0;
        for w in c.pts.windows(2) {
            let (n, long) = (mul(left(unit(w[0], w[1])), off), dist(w[0], w[1]));
            let steps = (long / c.kerf).ceil().max(1.0);
            for k in 0..steps as usize {
                let t = (k as f64 + 0.5) / steps;
                let p = add(mul(w[0], 1.0 - t), mul(w[1], t));
                let [a, b] = [n, mul(n, -1.0)].map(|n| {
                    self.at(add(p, n))
                        .filter(|p| p.kind == Kind::Part)
                        .map(|p| p.root)
                });
                if a.is_some() && a == b {
                    way += long / steps;
                }
            }
        }
        way
    }
}

/// Looks at the sheet beside each cut. `stay`: the places in metal that may stay.
pub fn look(
    f: &Field,
    join: &mut Join,
    pieces: &[Piece],
    (cuts, stay): (&[Cut], &[P]),
    effects: &[Effect],
) -> Vec<Beside> {
    let of = pieces.iter().map(|p| (p.root, p)).collect();
    let mut l = Look { f, join, of };
    let gap = 2.0 * f.cell();
    cuts.iter()
        .zip(effects)
        .map(|(c, e)| {
            let half = c.kerf / 2.0;
            let mut b = Beside::default();
            let (Some(first), Some(last)) = (c.pts.first(), c.pts.last()) else {
                return b;
            };
            b.pierce = l.around(*first, half + gap);
            b.near_pierce = l.around(*first, c.kerf.max(half + gap));
            b.end = l.around(*last, half + gap);
            let loose = e.frees.iter().filter_map(|r| l.of.get(r));
            let loose = loose.filter(|p| p.kind != Kind::Sheet);
            let freed = loose.map(|p| (p.root, p.area_mm2)).collect();
            let mut metal = |p| {
                let piece = l.join.piece(l.f, l.f.nearest(p))?;
                let held = l.join.is_held(piece);
                let part = l.of.get(&piece).is_some_and(|p| p.kind == Kind::Part);
                Some(Metal { piece, held, part })
            };
            let found = bridge(&c.pts, c.kerf, half + gap, &freed, &mut metal);
            b.bridge = found.holds;
            b.doubt = found.doubt.map(|r| r.gap);
            let t = Trail::new(&c.pts);
            let end = t.end_returns(3.0 * c.kerf);
            let end = end.min_by(|a, b| a.gap.total_cmp(&b.gap));
            let end = end.filter(|r| r.gap > c.kerf && r.gap <= 5.0 * c.kerf);
            let end = end.filter(|r| scrap_stays(&t, r, [half + gap, c.kerf], &mut metal));
            let bridge = found.scrap.is_some();
            let stays = found.scrap.or(end);
            b.scrap = stays.map(|r| Scrap::new(&t, &r, bridge, stay, &mut metal));
            if c.kerf > 0.0 {
                b.through = l.through(c, half + gap);
            }
            for (w, by) in c.pts.windows(2).zip(&c.by).filter(|(_, by)| **by != 0.0) {
                if dist(w[0], w[1]) < 1e-9 {
                    continue;
                }
                let mid = mul(add(w[0], w[1]), 0.5);
                // Away from the kerf's middle, towards the side that G41 or G42 names.
                let n = mul(left(unit(w[0], w[1])), by.signum() * (half + gap));
                let part = |p: Option<&Piece>| p.is_some_and(|p| p.kind == Kind::Part);
                let named = part(l.at(add(mid, n)));
                let edge = part(l.at(add(mid, mul(n, -1.0))));
                match (named, edge) {
                    (true, false) => b.wrong_side += 1,
                    (false, true) => b.right_side += 1,
                    _ => {}
                }
            }
            b
        })
        .collect()
}
