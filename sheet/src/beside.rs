//! The metal beside each cut, read from the last state of the sheet: round its pierce and its end, along
//! its path, and at the places where the path comes back near itself. The rules are in checks.rs.
//! Provenance: our own code, elementary geometry.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::cuts::Cut;
use crate::field::Field;
use crate::gap::{Metal, bridge, in_notch, may_stay};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece};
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
    /// What that bridge holds is the tongue in the notch of a part that came out.
    pub notch: Option<Tongue>,
    /// The width of a bridge at the mouth of a notch, and the tongue that it holds, in a cut that also
    /// goes round the part.
    pub across: Option<(f64, Tongue)>,
    /// The scrap that the user lets stay: the number of the user's place, and the width of the bridge
    /// that holds it.
    pub scrap: BTreeMap<usize, f64>,
    /// How far the ends of the cut are from its path, when no place of the user excuses that.
    pub open_end: Option<OpenEnd>,
    /// The user's place excuses an end of the cut that is near its path.
    pub excused: bool,
    /// The width of a bridge that can be a missed end or a shape on purpose.
    pub doubt: Option<f64>,
    /// The way (mm) that the cut goes with one part on both of its sides.
    pub through: f64,
}

/// The tongue in a notch: the box round it (mm), and the middle of the bridge that holds it.
#[derive(Debug, Clone, Copy)]
pub struct Tongue {
    pub min: P,
    pub max: P,
    pub at: P,
}

impl Tongue {
    fn new(t: &Trail, r: &Return) -> Tongue {
        let round = t.round(r);
        let far =
            |f: fn(f64, f64) -> f64| [0, 1].map(|k| round.iter().map(|p| p[k]).fold(r.at[0][k], f));
        Tongue {
            min: far(f64::min),
            max: far(f64::max),
            at: mul(add(r.at[0], r.at[1]), 0.5),
        }
    }
}

/// An end of a cut that is near its path and does not reach it.
#[derive(Debug, Clone, Copy)]
pub struct OpenEnd {
    pub gap: f64,
    pub notch: Option<Tongue>,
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

/// The ends of the cut that are near its path: the first and the last one, each at its nearest place.
/// `named` and `notch` look at what such an end leaves on the sheet.
fn ends(
    b: &mut Beside,
    t: &Trail,
    kerf: f64,
    mut notch: impl FnMut(&Return) -> bool,
    mut named: impl FnMut(&Return) -> Vec<usize>,
) {
    for first in [true, false] {
        let all = t.end_returns(3.0 * kerf);
        let one = all.filter(|r| (r.from == 0.0) == first);
        let Some(r) = one.min_by(|a, b| a.gap.total_cmp(&b.gap)) else {
            continue;
        };
        if r.gap <= kerf || r.gap > 5.0 * kerf || r.gap >= 0.25 * r.way {
            continue;
        }
        let notch = notch(&r);
        let places = if notch { named(&r) } else { Vec::new() };
        b.excused |= !places.is_empty();
        for k in &places {
            let gap = b.scrap.entry(*k).or_insert(r.gap);
            *gap = gap.min(r.gap);
        }
        if places.is_empty() && b.open_end.is_none_or(|e| r.gap < e.gap) {
            b.open_end = Some(OpenEnd {
                gap: r.gap,
                notch: notch.then(|| Tongue::new(t, &r)),
            });
        }
    }
}

/// Looks at the sheet beside each cut. `places`: where the user lets the metal in a notch stay.
pub fn look(
    f: &Field,
    join: &mut Join,
    pieces: &[Piece],
    cuts: &[Cut],
    effects: &[Effect],
    places: &[P],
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
            let found = bridge(&c.pts, c.kerf, half + gap, &freed, places, &mut metal);
            b.bridge = found.holds;
            b.scrap = found.scrap.iter().map(|(k, r)| (*k, r.gap)).collect();
            b.doubt = found.doubt.map(|r| r.gap);
            let t = Trail::new(&c.pts);
            let look = std::cell::RefCell::new(&mut metal);
            let notch =
                |r: &Return| in_notch(&t, r, [half + gap, c.kerf], |p| look.borrow_mut()(p));
            b.notch = found.holds.filter(notch).map(|r| Tongue::new(&t, &r));
            b.across = found.across.map(|r| (r.gap, Tongue::new(&t, &r)));
            let named = |r: &Return| may_stay(&t, r, places, |p| look.borrow_mut()(p));
            ends(&mut b, &t, c.kerf, notch, named);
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
