//! The metal beside each cut, read from the last state of the sheet: round its pierce and its end, along
//! its path, and at the places where the path comes back near itself. The rules are in checks.rs.
//! Provenance: our own code, elementary geometry.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::cuts::Cut;
use crate::field::Field;
use crate::gap::{Metal, Path, bridge, in_notch, may_stay, no_spurs, same_metal, turned};
use crate::geom::{P, add, dist, left, mul, unit};
use crate::held::ROUNDING;
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece};
use crate::tongue::Tongue;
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
    /// The tongues in the notches of a part that came out, which the user does not let stay.
    pub notches: Vec<Tongue>,
    /// The scrap that the user lets stay, by the number of the user's place.
    pub scrap: BTreeMap<usize, Tongue>,
    /// The ends of the cut that are near its path: how far, when that is not at a notch; the tongues that
    /// they leave in a notch and that are not in `notches`; and one is at metal that is named already, in
    /// `notches` or in `scrap`.
    pub open_end: Option<f64>,
    pub end_notches: Vec<Tongue>,
    pub end_named: bool,
    /// The width of a bridge that can be a missed end or a shape on purpose.
    pub doubt: Option<f64>,
    /// What is in a notch when the cut that goes round the part also goes across the mouth, and stops
    /// short. That can be a lead of a right, open notch, so it says nothing against the rest of the cut.
    pub mouth: Vec<Tongue>,
    /// The widths of the bridges across the mouth of a notch that `--tabs` allows. They are not in `mouth`.
    pub tabs: Vec<f64>,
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

/// The ends of the cut that are near its path: the first and the last one, each at its nearest place.
/// `known`: the bridges of the metal in `notches`. `notch` and `named` look at what such an end leaves on
/// the sheet.
fn ends(
    b: &mut Beside,
    t: &Trail,
    kerf: f64,
    known: &[Return],
    notch: impl Fn(&Return) -> Option<Tongue>,
    named: impl Fn(&Return) -> Vec<usize>,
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
        let Some(left) = notch(&r) else {
            b.open_end = Some(b.open_end.map_or(r.gap, |g| g.min(r.gap)));
            continue;
        };
        let places = named(&r);
        for k in &places {
            let one = b.scrap.entry(*k).or_insert(left);
            if left.gap < one.gap {
                *one = left;
            }
        }
        if !places.is_empty() || known.iter().any(|b| same_metal(&r, b)) {
            b.end_named = true;
        } else {
            b.end_notches.push(left);
        }
    }
}

/// Looks at the sheet beside each cut. `places`: where the user lets the metal in a notch stay. `tab`:
/// the widest metal (mm) that the user lets hold a piece.
pub fn look(
    f: &Field,
    join: &mut Join,
    pieces: &[Piece],
    cuts: &[Cut],
    effects: &[Effect],
    places: &[P],
    tab: Option<f64>,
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
            let freed: BTreeMap<u32, f64> = loose.map(|p| (p.root, p.area_mm2)).collect();
            let mut metal = |p| {
                let piece = l.join.piece(l.f, l.f.nearest(p))?;
                let held = l.join.is_held(piece);
                let part = l.of.get(&piece).is_some_and(|p| p.kind == Kind::Part);
                Some(Metal { piece, held, part })
            };
            let path = Path::plain(&c.pts);
            let found = bridge(&path, c.kerf, half + gap, &freed, places, &mut metal);
            b.bridge = found.holds;
            // Where metal is named already.
            let mut said: Vec<P> = found.all().map(Return::middle).collect();
            let is_tab = |r: &Return| tab.is_some_and(|w| r.gap <= w + c.kerf + ROUNDING);
            let (tabs, mouth): (Vec<Return>, Vec<Return>) =
                found.mouth.into_iter().partition(is_tab);
            b.tabs = tabs.iter().map(|r| r.gap).collect();
            b.doubt = found.doubt.map(|r| r.gap);
            let t = Trail::new(&c.pts);
            let look = std::cell::RefCell::new(&mut metal);
            let allowed =
                |r: &Return, places: &[P]| may_stay(&t, r, places, |p| look.borrow_mut()(p));
            let tongue = |r: &Return| Tongue::new(&t, r, |p| !allowed(r, &[p]).is_empty());
            let notch = |r: &Return| {
                let is = in_notch(&t, r, [half + gap, c.kerf], |p| look.borrow_mut()(p));
                is.then(|| tongue(r))
            };
            b.scrap = found.scrap.iter().map(|(k, r)| (*k, tongue(r))).collect();
            b.notches = found.notches.iter().map(tongue).collect();
            b.mouth = mouth.iter().map(tongue).collect();
            // The mouth of a notch that only the end of the path goes across, or only its start.
            let ask = |p| look.borrow_mut()(p);
            for path in turned(&c.pts, c.kerf, half + gap, &freed, ask) {
                let ask = |p| path.read(p, ask(p));
                let more = bridge(&path, c.kerf, half + gap, &freed, places, ask);
                let t = Trail::new(&path.pts);
                let tongue = |r: &Return| {
                    let stays = |p| !may_stay(&t, r, &[p], ask).is_empty();
                    Tongue::in_ring(&no_spurs(&t.round(r), half), r, stays)
                };
                for (k, r) in &more.scrap {
                    b.scrap.entry(*k).or_insert_with(|| tongue(r));
                }
                for r in &more.mouth {
                    if said.iter().any(|at| dist(*at, r.middle()) <= c.kerf) {
                        continue;
                    }
                    said.push(r.middle());
                    if is_tab(r) {
                        b.tabs.push(r.gap);
                    } else {
                        b.mouth.push(tongue(r));
                    }
                }
            }
            let named = |r: &Return| allowed(r, places);
            ends(&mut b, &t, c.kerf, &found.notches, notch, named);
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
