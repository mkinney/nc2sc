//! A path that nearly closes between its leads: a piece was meant to come out, and a narrow bridge
//! of metal still holds it. The ends of such a cut are on the leads, far from the outline, so each
//! two places of the path are looked at, and the metal beside them after the last cut (#121).
//! Provenance: our own rule, elementary geometry.

use std::collections::{BTreeMap, BTreeSet};

use crate::geom::{P, add, dist, dot, inside, mul, sub, unit};
use crate::trail::{Return, Trail};

/// The widest bridge that counts, in kerfs: the same as for the end of a cut (`checks.rs`).
const WIDEST: f64 = 5.0;
/// Places looked at along the path between the two ends of a bridge.
const ROUND: usize = 64;
/// Most places looked at for the pieces along the path.
const MOST: f64 = 20_000.0;
/// The share of the places beside the path that must be one piece in [`scrap_stays`]. The leads of
/// the cut are in it, with the sheet on both sides.
const MOSTLY: f64 = 0.75;
/// A gap this many times the average width of the piece is a side left open, and no doubt.
const WIDTH_IN_DOUBT: f64 = 2.0;

/// The metal at a place after the last cut: the piece it is in, and whether that hangs on the sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metal {
    pub piece: u32,
    pub held: bool,
    /// It is a part, not scrap or the sheet.
    pub part: bool,
}

/// What [`bridge`] finds: the bridge that holds a piece, those of [`in_notch`], one for each notch, those
/// of them with scrap that the user lets stay (by the number of the user's place), and one that can be
/// either a missed end or a shape on purpose: it fails just one of the rules for the shape. `mouth` is
/// one in doubt that is across the mouth of a notch.
#[derive(Debug, Clone, Default)]
pub struct Bridges {
    pub holds: Option<Return>,
    pub notches: Vec<Return>,
    /// Those that hold the piece in a notch, in the cut that also goes round the part ([`across_mouth`]),
    /// one for each notch. They are not in `notches`.
    pub across: Vec<Return>,
    pub scrap: BTreeMap<usize, Return>,
    pub doubt: Option<Return>,
    pub mouth: Option<Return>,
}

/// Of two bridges, the one that holds much more counts, else the narrower one.
fn better(r: &Return, b: &Return) -> bool {
    r.area > 2.0 * b.area || (r.gap < b.gap && 2.0 * r.area >= b.area)
}

/// They have half or more of the shorter way in common: two looks at one piece of metal.
pub fn same_metal(r: &Return, b: &Return) -> bool {
    let shared = (r.from + r.way).min(b.from + b.way) - r.from.max(b.from);
    shared >= 0.5 * r.way.min(b.way)
}

/// The path stops short: at one of the two places it runs towards the other one, to 60 degrees.
/// Two turns of a spiral and the sides of a slot run past each other.
fn stops_short(t: &Trail, r: &Return) -> bool {
    let [p, q] = r.at;
    let towards =
        |from: Option<P>, at: P, to: P| from.is_some_and(|f| dot(unit(f, at), unit(at, to)) > 0.5);
    towards(t.place(r.from + r.way - r.gap), q, p) || towards(t.place(r.from + r.gap), p, q)
}

/// Behind the bridge the two sides go apart, to twice its width within three times its width. The
/// sides of a tongue that is a little wider at its tip do not.
fn opens(t: &Trail, r: &Return) -> bool {
    let s = (3.0 * r.gap).min(r.way / 3.0);
    let ends = (t.place(r.from + s), t.place(r.from + r.way - s));
    matches!(ends, (Some(a), Some(b)) if dist(a, b) >= 2.0 * r.gap)
}

/// Within three bridge widths of the two places the path runs beside itself, the same way, no
/// further apart than 1.5 bridge widths: a turn of a spiral. The line across is square to both, to
/// 7 degrees each. A lead-in that comes over a missed end at a steeper angle than twice that is
/// no such turn; one at a flatter angle is mostly within a kerf of the end, which then closes.
fn spiral(t: &Trail, r: &Return, kerf: f64) -> bool {
    let (g, h) = (r.gap, 0.1 * kerf);
    // Each place with its direction, the first one's from there on, the last one's up to there:
    // the path can turn into a lead at it.
    let first = |way: f64| t.place(way).zip(t.place(way + h));
    let last = |way: f64| t.place(way).zip(t.place(way - h));
    let square = |a: f64, b: f64| {
        let (Some((p, on)), Some((q, back))) = (first(a), last(b)) else {
            return false;
        };
        let (along, dir, across) = (unit(p, on), unit(back, q), unit(p, q));
        // Round a small piece the two can be one place, which is not beside itself.
        b - a > g
            && dist(p, q) <= 1.5 * g
            && dot(along, dir) > 0.95
            && dot(across, along).abs() < 0.12
            && dot(across, dir).abs() < 0.12
    };
    // From the two places outwards: 0, 1, -1, 2, -2, ...
    let out = |k: i32, step: f64| f64::from(if k % 2 == 1 { k / 2 + 1 } else { -k / 2 }) * step;
    let steps = (0..=24).map(|i| r.from + out(i, g / 4.0));
    // A path of just one turn is beside itself only at its first and last point.
    let points = t.points(r.from - 3.0 * g, r.from + 3.0 * g);
    let length = t.points(0.0, f64::MAX).last().copied().unwrap_or(0.0);
    steps.chain(points.iter().copied()).any(|a| {
        let Some((p, on)) = first(a) else {
            return false;
        };
        (0..=24).any(|j| {
            let b = r.from + r.way + out(j, g / 4.0);
            let Some(q) = t.place(b).filter(|q| dist(p, *q) <= 2.0 * g) else {
                return false;
            };
            // The steps are coarse: one of the two places moves until the line across is square.
            let ahead = dot(sub(q, p), unit(p, on));
            square(a, (b - ahead).min(length)) || square(a + ahead, b)
        })
    })
}

/// The path itself goes between the two places: they are two turns of a spiral apart.
fn crossed(t: &Trail, r: &Return) -> bool {
    let [p, q] = r.at;
    let short = mul(sub(q, p), 0.1);
    t.crosses(add(p, short), sub(q, short))
}

/// After the last cut the bridge still joins what is inside of the path to what is outside of it.
/// `beside` is how far from the path its two sides are looked at, `metal` says what is at a place.
/// Not so when a later cut let the piece go (most of the inside is no longer the bridge's piece),
/// or when the path is the edge of a piece on its outer side that came out. The leads of a hole lie
/// in its slug, so a loose slug is on both sides of a lead: a loose piece must be most of the metal
/// along the outside too, as a loose part is round a hole that does not close.
fn holds(t: &Trail, r: &Return, beside: f64, metal: &mut impl FnMut(P) -> Option<Metal>) -> bool {
    let inner = if r.on_left { beside } else { -beside };
    let mut near = Vec::new();
    for k in 1..=4 {
        let s = (0.5 * r.gap * f64::from(k)).min(r.way / 2.0);
        for way in [r.from + s, r.from + r.way - s] {
            near.extend(t.beside(way, -inner).and_then(&mut *metal));
        }
    }
    // A different cut can have split the bridge along its length: each strip can hold.
    let mut strips: Vec<Metal> = Vec::new();
    for k in 1..16 {
        let across = mul(sub(r.at[1], r.at[0]), f64::from(k) / 16.0);
        let strip = metal(add(r.at[0], across));
        strips.extend(strip.filter(|b| near.contains(b)));
    }
    // Asked before the way round, which takes long: a path that closes has many such places.
    if strips.is_empty() {
        return false;
    }
    let mut side = |off: f64| -> Vec<Metal> {
        let round = (1..ROUND).map(|k| r.from + r.way * k as f64 / ROUND as f64);
        let round = round.filter_map(|way| t.beside(way, off));
        round.filter_map(&mut *metal).collect()
    };
    let (inside, outside) = (side(inner), side(-inner));
    let most = |of: &[Metal], b: Metal| {
        let same = of.iter().filter(|m| m.piece == b.piece).count();
        same > 0 && 2 * same >= of.len()
    };
    let holds = |b: &Metal| most(&inside, *b) && (b.held || most(&outside, *b));
    strips.iter().any(holds)
}

/// What is inside of the path between the two places is the tongue in a notch: it hangs on the
/// sheet, the outside of the path is the edge of a part that came out, and the same cut goes on along
/// that part past the two places. It can be scrap or a piece that is wanted: the program does not
/// say, so only the user can let it stay ([`may_stay`], #155).
pub fn in_notch(
    t: &Trail,
    r: &Return,
    [beside, step]: [f64; 2],
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> bool {
    let inner = if r.on_left { beside } else { -beside };
    let mut most = |off: f64| -> Option<Metal> {
        let round = (1..ROUND).map(|k| r.from + r.way * k as f64 / ROUND as f64);
        let all: Vec<Metal> = round
            .filter_map(|way| t.beside(way, off).and_then(&mut metal))
            .collect();
        let same = |m: &Metal| all.iter().filter(|n| *n == m).count();
        let found = all.iter().max_by_key(|m| same(m))?;
        (same(found) as f64 >= MOSTLY * all.len() as f64).then_some(*found)
    };
    if !most(inner).is_some_and(|m| m.held) {
        return false;
    }
    let Some(part) = most(-inner).filter(|m| m.part && !m.held) else {
        return false;
    };
    goes_on(t, r, -inner, step, part, &mut metal)
}

/// The cut goes across the mouth of a notch and stops short: what is inside of the path between the
/// two places is a tongue that hangs on the sheet, and the outside is the edge of one part that came
/// out, but for a slit of more than a kerf with the metal of the tongue on both of its sides. The cut
/// goes on along that part past the two places, so one cut goes round the piece and the part (#186).
/// A notch that is meant to be open has the part along all of its outside: it is not this. Nor is one
/// with loops at its lips: inside of the path there is the slug of the loop.
pub fn across_mouth(
    t: &Trail,
    r: &Return,
    [beside, step]: [f64; 2],
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> bool {
    let inner = if r.on_left { beside } else { -beside };
    let count = (r.way / step).ceil().clamp(ROUND as f64, MOST) as usize;
    let mut side = |off: f64| -> Vec<Option<Metal>> {
        let ways = (0..count).map(|k| r.from + r.way * (k as f64 + 0.5) / count as f64);
        ways.map(|way| t.beside(way, off).and_then(&mut metal))
            .collect()
    };
    let (inside, outside) = (side(inner), side(-inner));
    let share = |of: &[Option<Metal>], m: Metal| of.iter().filter(|n| **n == Some(m)).count();
    let most = |of: &[Option<Metal>], ask: fn(&Metal) -> bool| {
        let all = of.iter().flatten().filter(|m| ask(m));
        all.copied().max_by_key(|m| share(of, *m))
    };
    let enough =
        |n: usize, of: &[Option<Metal>]| n as f64 >= MOSTLY * of.iter().flatten().count() as f64;
    let Some(tongue) = most(&inside, |m| m.held) else {
        return false;
    };
    let Some(part) = most(&outside, |m| m.part && !m.held) else {
        return false;
    };
    let sides = inside.iter().zip(&outside);
    let slit = sides.filter(|(i, o)| **i == Some(tongue) && i == o).count();
    enough(share(&inside, tongue), &inside)
        && enough(share(&outside, tongue) + share(&outside, part), &outside)
        && slit as f64 * r.way / count as f64 > step
        && goes_on(t, r, -inner, step, part, &mut metal)
}

/// The cut goes along `part`, at `off` from its path, for more than 5 kerfs outside of the two places.
fn goes_on(
    t: &Trail,
    r: &Return,
    off: f64,
    step: f64,
    part: Metal,
    metal: &mut impl FnMut(P) -> Option<Metal>,
) -> bool {
    let count = (t.length() / step).ceil().min(MOST) as usize;
    let ways = (0..count).map(|k| (k as f64 + 0.5) * t.length() / count as f64);
    let past = ways.filter(|way| *way < r.from || *way > r.from + r.way);
    let along = past.filter(|way| t.beside(*way, off).and_then(&mut *metal) == Some(part));
    along.count() as f64 * t.length() / count as f64 > WIDEST * step
}

/// Which of the user's `places` lie in the metal that the notch of [`in_notch`] leaves on the sheet:
/// inside of the path between the two places of `r`, and on the metal, not in a kerf.
pub fn may_stay(
    t: &Trail,
    r: &Return,
    places: &[P],
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> Vec<usize> {
    if places.is_empty() {
        return Vec::new();
    }
    let round = t.round(r);
    let mut on = |p: P| inside(p, &round) && metal(p).is_some_and(|m| m.held);
    (0..places.len()).filter(|k| on(places[*k])).collect()
}

/// The area of the pieces in `freed` that lie along the path between the two places, on either side.
/// The other parts of a chain of parts say nothing about this one, so they do not count.
fn freed_along(
    t: &Trail,
    r: &Return,
    [beside, step]: [f64; 2],
    freed: &BTreeMap<u32, f64>,
    metal: &mut impl FnMut(P) -> Option<Metal>,
) -> f64 {
    if freed.is_empty() {
        return 0.0;
    }
    let count = (r.way / step).ceil().clamp(ROUND as f64, MOST) as usize;
    let along: BTreeSet<u32> = (0..=count)
        .flat_map(|k| [beside, -beside].map(|off| (r.from + r.way * k as f64 / count as f64, off)))
        .filter_map(|(way, off)| metal(t.beside(way, off)?).map(|m| m.piece))
        .collect();
    along.iter().filter_map(|p| freed.get(p)).sum()
}

/// The bridge that holds the piece inside of a path that nearly closes. It is wider than the kerf,
/// and narrower than the piece is on average. Places within a kerf of each other are no bridge, and
/// they do not hide one. Of two bridges, the [`better`] one counts. `beside` and `metal`: see
/// [`holds`]. `freed` has the pieces that this cut let go, with their areas: the bridge must hold more
/// than what came off round it. The bridges of [`in_notch`] are kept apart, also from those with one of
/// the user's `places` in their metal, and hide no other one. So is one in doubt: too wide for the
/// piece, or beside the path like a turn of a spiral, or with sides that hardly go apart, or not at the
/// end of a side. Nothing that this cut let go may lie along it.
pub fn bridge(
    pts: &[P],
    kerf: f64,
    beside: f64,
    freed: &BTreeMap<u32, f64>,
    places: &[P],
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> Bridges {
    let t = Trail::new(pts);
    let mut found = Bridges::default();
    // Too wide for the way between them, or within a kerf of each other.
    let skip = |[least, most]: [f64; 2], way: f64| least >= 0.25 * way || most <= kerf;
    t.any_return(WIDEST * kerf, 3.0 * kerf, skip, |_, _, r| {
        // The gap against the width of the piece: twice its area over its perimeter.
        let width = r.gap * (r.way + r.gap) / (2.0 * r.area);
        if r.gap <= kerf || r.gap >= 0.25 * r.way || width >= WIDTH_IN_DOUBT {
            return false;
        }
        let place = |found: &Option<Return>| found.as_ref().is_none_or(|b| better(&r, b));
        // One across the mouth of a notch counts beside a bridge that holds more: see below.
        let hidden = !place(&found.holds);
        if found
            .across
            .iter()
            .any(|b| same_metal(&r, b) && !better(&r, b))
        {
            return false;
        }
        // A gap that is wide for the piece can fail both of the first two: that is one doubt.
        let narrow = width < 1.0 && opens(&t, &r);
        let mut fails = usize::from(!narrow) + usize::from(!stops_short(&t, &r));
        if fails > 1 || fails == 1 && !place(&found.doubt) {
            return false;
        }
        // One look first, for the time: a round hole has many such places across its slug.
        let middle = mul(add(r.at[0], r.at[1]), 0.5);
        if fails == 1 && metal(middle).is_some_and(|m| freed.contains_key(&m.piece)) {
            return false;
        }
        if !holds(&t, &r, beside, &mut metal) {
            return false;
        }
        fails += usize::from(spiral(&t, &r, kerf));
        if fails > 1 || crossed(&t, &r) {
            return false;
        }
        // Beside a part that came out, a place in doubt is a strip of the skeleton.
        let off = freed_along(&t, &r, [beside, kerf], freed, &mut metal);
        // But a cut across the mouth of a notch is there for a piece. The part round it is often
        // larger than that piece, so its area says nothing.
        let across = off > 0.0 && across_mouth(&t, &r, [beside, kerf], &mut metal);
        if !across && (hidden || r.area <= 2.0 * off || fails == 1 && off > 0.0) {
            return false;
        }
        let notch = across || in_notch(&t, &r, [beside, kerf], &mut metal);
        if notch && fails == 0 {
            let named = may_stay(&t, &r, places, &mut metal);
            for k in &named {
                let one = found.scrap.entry(*k).or_insert(r);
                if better(&r, one) {
                    *one = r;
                }
            }
            let all = if across {
                &mut found.across
            } else {
                &mut found.notches
            };
            let known = |b: &Return| same_metal(&r, b);
            if named.is_empty() && all.iter().all(|b| !known(b) || better(&r, b)) {
                all.retain(|b| !known(b));
                all.push(r);
            }
        }
        // A wide mouth of a notch is no missed end, but a cut across it that stops short can be one.
        if notch && !(across && fails == 1) {
            return false;
        }
        let kind = match (fails, across) {
            (0, _) => &mut found.holds,
            (_, false) => &mut found.doubt,
            (_, true) => &mut found.mouth,
        };
        if place(kind) {
            *kind = Some(r);
        }
        false
    });
    // One piece of metal is said once.
    let across = &found.across;
    let known = |r: &Return| across.iter().any(|b| same_metal(r, b));
    found.notches.retain(|r| !known(r));
    found
}

#[cfg(test)]
mod tests;
