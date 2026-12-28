//! A cut that comes back to its own path and goes on: the loop between can be gone round either way for
//! the same kerf (#188). Provenance: our own rule, elementary geometry.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::slug::{Slug, slugs};
use super::{MOST, Metal, ROUND, WIDEST};
use crate::geom::{P, dist, dot, sub};
use crate::trail::{Return, Trail, nearest};

/// Most paths with turned loops, for each of the two kinds of loop in [`turned`].
const PATHS: usize = 4;
/// How far the path is looked at before and after a loop, in kerfs, and the places in each kerf.
const LEG: usize = 3;
const FINE: usize = 4;

/// The path of a cut, or the same with loops of it turned.
pub struct Path<'a> {
    pub pts: Cow<'a, [P]>,
    /// A larger piece came off in the same cut: see [`between_parts`].
    pub in_chain: bool,
    /// What the leads of its turned loops cut off where they cross.
    pub slugs: Vec<Slug>,
}

impl Path<'_> {
    /// The path as it is programmed.
    pub fn plain(pts: &[P]) -> Path<'_> {
        Path {
            pts: pts.into(),
            in_chain: false,
            slugs: Vec::new(),
        }
    }

    /// The metal at `p` as the rules of gap.rs read it beside this path; `now` is there.
    pub fn read(&self, p: P, now: Option<Metal>) -> Option<Metal> {
        self.slugs.iter().fold(now, |m, s| s.read(p, m))
    }
}

pub(super) fn end(r: &Return) -> f64 {
    r.from + r.way
}

/// Adds `r` to `loops`; of two loops that begin and end within 3 kerfs of each other, the one that closes
/// better stays.
pub(super) fn collect(loops: &mut Vec<Return>, r: Return, kerf: f64) {
    let near = |a: f64, b: f64| (a - b).abs() <= 3.0 * kerf;
    let same = |b: &&mut Return| near(b.from, r.from) && near(end(b), end(&r));
    match loops.iter_mut().find(same) {
        Some(b) if r.gap < b.gap => *b = r,
        Some(_) => {}
        None => loops.push(r),
    }
}

/// The path `pts` with loops of it gone round the other way: loops that the path closes to within half a
/// kerf and after or before which it goes on for more than a kerf. A small loop at a lip of a notch has
/// its own slug, and stays as it is. `freed` has the pieces that this cut let go, with their areas,
/// `beside` is how far from the path its two sides are looked at, `metal` says what is at a place.
/// The rules of gap.rs look at one run of the path between two near places. When a notch is cut first,
/// then the part round it, and the last side of the part goes on over the mouth, the piece in the notch
/// lies along two runs: the notch, and the end of the path. With the loop round the part turned, the two
/// follow each other.
/// Two kinds of loop are turned: one with the area of the largest piece in `freed` or more, each in a path
/// of its own, and one that goes [`round_its_part`]: the same cut can go round a larger part too (#190).
/// Those that do not overlap are turned in one path, so that a long chain of parts has all of them.
pub fn turned(
    pts: &[P],
    kerf: f64,
    beside: f64,
    freed: &BTreeMap<u32, f64>,
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> Vec<Path<'static>> {
    let areas = || freed.values().copied();
    let (Some(largest), Some(least)) = (areas().reduce(f64::max), areas().reduce(f64::min)) else {
        return Vec::new();
    };
    let t = Trail::new(pts);
    let (mut large, mut small): (Vec<Return>, Vec<Return>) = (Vec::new(), Vec::new());
    t.any_return(
        0.5 * kerf,
        3.0 * kerf,
        |_, _| false,
        |_, _, r| {
            if r.area < least || r.from <= kerf && t.length() - end(&r) <= kerf {
                return false;
            }
            let all = if r.area >= largest {
                &mut large
            } else {
                &mut small
            };
            collect(all, r, kerf);
            false
        },
    );
    let by_way = |a: &Return, b: &Return| b.way.total_cmp(&a.way);
    large.sort_by(by_way);
    small.extend(large.iter().skip(PATHS));
    large.truncate(PATHS);
    small.sort_by(by_way);
    // Where the path runs over itself for a while, each place there closes the same loop.
    let same = |a: &Return, b: &Return| {
        let shared = end(a).min(end(b)) - a.from.max(b.from);
        (a.way - b.way).abs() <= 3.0 * kerf && shared >= 0.5 * a.way
    };
    let mut groups: Vec<Vec<Return>> = Vec::new();
    for r in small {
        let known = |b: &Return| same(b, &r);
        if large.iter().any(known) || groups.iter().flatten().any(known) {
            continue;
        }
        let clear = |b: &Return| end(b) <= r.from || end(&r) <= b.from;
        let free = groups.iter().position(|g| g.iter().all(clear));
        if free.is_none() && groups.len() == PATHS
            || !round_its_part(&t, &r, [beside, kerf], freed, &mut metal)
        {
            continue;
        }
        match free {
            Some(k) => groups[k].push(r),
            None => groups.push(vec![r]),
        }
    }
    let mut cut_off = |r: &Return| slugs(&t, r, [beside, kerf], freed, &mut metal);
    let one = |r: &Return| Path {
        pts: t.turned(r).into(),
        in_chain: false,
        slugs: cut_off(r),
    };
    let mut out: Vec<Path> = large.iter().map(one).collect();
    out.extend(groups.into_iter().map(|mut group| {
        // The last loop first: the way to the others stays the same.
        group.sort_by(|a, b| b.from.total_cmp(&a.from));
        let turn = |path: Vec<P>, r: &Return| Trail::new(&path).turned(r);
        Path {
            pts: group.iter().fold(pts.to_vec(), turn).into(),
            in_chain: true,
            slugs: group.iter().flat_map(&mut cut_off).collect(),
        }
    }));
    out
}

/// One piece that this cut let go lies along half of the inside of the loop or more, and it is no loop at
/// a corner. At a corner the part lies along the path just before the loop and also just after it, and it
/// is larger than the loop. Another part of the same cut lies along one of the two at most.
fn round_its_part(
    t: &Trail,
    r: &Return,
    [beside, kerf]: [f64; 2],
    freed: &BTreeMap<u32, f64>,
    metal: &mut impl FnMut(P) -> Option<Metal>,
) -> bool {
    let mut at = |way: f64, off: f64| -> Option<u32> {
        let piece = metal(t.beside(way, off)?)?.piece;
        freed.contains_key(&piece).then_some(piece)
    };
    let mut leg = |from: f64, step: f64| -> BTreeSet<u32> {
        let ways = (1..=LEG * FINE).map(|k| from + step * k as f64 / FINE as f64);
        ways.flat_map(|way| [(way, beside), (way, -beside)])
            .filter_map(|(way, off)| at(way, off))
            .collect()
    };
    let (before, after) = (leg(r.from, -kerf), leg(end(r), kerf));
    if before.intersection(&after).any(|p| freed[p] > r.area) {
        return false;
    }
    let inner = if r.on_left { beside } else { -beside };
    let count = (r.way / kerf).ceil().clamp(ROUND as f64, MOST) as usize;
    let mut along: BTreeMap<u32, usize> = BTreeMap::new();
    for k in 0..count {
        let way = r.from + r.way * (k as f64 + 0.5) / count as f64;
        if let Some(p) = at(way, inner) {
            *along.entry(p).or_default() += 1;
        }
    }
    along.values().any(|n| 2 * n >= count)
}

/// Two parts that this cut let go lie at the two places of `r`, to within a kerf along the path: between
/// them is a strip of the skeleton, and no mouth of a notch. The slug of a loop at a lip, up to 5 kerfs
/// wide, is no part.
pub fn between_parts(
    t: &Trail,
    r: &Return,
    [beside, kerf]: [f64; 2],
    freed: &BTreeMap<u32, f64>,
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> bool {
    let steps = -(FINE as i32)..=FINE as i32;
    let near = |way: f64| steps.clone().map(move |k| (way, f64::from(k)));
    let ways = near(r.from).chain(near(end(r)));
    let parts: BTreeSet<u32> = ways
        .map(|(way, k)| way + kerf * k / FINE as f64)
        .flat_map(|way| [t.beside(way, beside), t.beside(way, -beside)])
        .filter_map(|p| metal(p?).map(|m| m.piece))
        .filter(|p| freed.get(p).is_some_and(|a| *a > (WIDEST * kerf).powi(2)))
        .collect();
    parts.len() > 1
}

/// `ring` without the places where it goes out and comes back over itself, to within `near`: the metal
/// in the ring does not reach there. A turned path can run back along a side of the part before it goes
/// round the piece.
pub fn no_spurs(ring: &[P], near: f64) -> Vec<P> {
    let on = |p: P, a: P, b: P| dist(p, nearest(p, a, b)) <= near;
    let mut out: Vec<P> = Vec::new();
    for &c in ring {
        while let [.., a, b] = out[..] {
            let back = dot(sub(b, a), sub(c, b)) < 0.0;
            if !back || !on(c, a, b) && !on(a, b, c) {
                break;
            }
            out.pop();
        }
        if out.last().is_none_or(|b| dist(*b, c) > 1e-9) {
            out.push(c);
        }
    }
    out
}
