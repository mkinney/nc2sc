//! A path that nearly closes between its leads: a piece was meant to come out, and a narrow bridge
//! of metal still holds it. The ends of such a cut are on the leads, far from the outline, so each
//! two places of the path are looked at, and the metal beside them after the last cut (#121).
//! Provenance: our own rule, elementary geometry.

use std::collections::{BTreeMap, BTreeSet};

use crate::geom::{P, add, dist, dot, mul, sub, unit};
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

/// The metal at a place after the last cut: the piece it is in, and whether that hangs on the sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metal {
    pub piece: u32,
    pub held: bool,
    /// It is a part, not scrap or the sheet.
    pub part: bool,
}

/// What [`bridge`] finds: the bridge that holds a piece, and one that only holds scrap.
#[derive(Debug, Clone, Default)]
pub struct Bridges {
    pub holds: Option<Return>,
    pub scrap: Option<Return>,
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
        dist(p, q) <= 1.5 * g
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

/// What is inside of the path between the two places is meant to stay: it hangs on the sheet, the
/// outside of the path is the edge of a part that came out, and the same cut goes on along that part
/// past the two places. So it is the tongue in a notch of that part. A piece of its own that fills
/// such a notch has only a lead there, and it can be wanted (#155).
pub fn scrap_stays(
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
    let count = (t.length() / step).ceil().min(MOST) as usize;
    let ways = (0..count).map(|k| (k as f64 + 0.5) * t.length() / count as f64);
    let past = ways.filter(|way| *way < r.from || *way > r.from + r.way);
    let along = past.filter(|way| t.beside(*way, -inner).and_then(&mut metal) == Some(part));
    along.count() as f64 * t.length() / count as f64 > WIDEST * step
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
/// they do not hide one. Of two bridges, the one that holds much more counts, else the narrower
/// one. `beside` and `metal`: see [`holds`]. `freed` has the pieces that this cut let go, with their
/// areas: the bridge must hold more than what came off round it. A bridge of [`scrap_stays`] is kept
/// apart, and hides no other one.
pub fn bridge(
    pts: &[P],
    kerf: f64,
    beside: f64,
    freed: &BTreeMap<u32, f64>,
    mut metal: impl FnMut(P) -> Option<Metal>,
) -> Bridges {
    let t = Trail::new(pts);
    let mut best: Option<Return> = None;
    let mut scrap: Option<Return> = None;
    let better =
        |r: &Return, b: &Return| r.area > 2.0 * b.area || (r.gap < b.gap && 2.0 * r.area >= b.area);
    // Too wide for the way between them, or within a kerf of each other.
    let skip = |[least, most]: [f64; 2], way: f64| least >= 0.25 * way || most <= kerf;
    t.any_return(WIDEST * kerf, 3.0 * kerf, skip, |_, _, r| {
        if r.gap > kerf
            && r.gap < 0.25 * r.way
            && r.gap * (r.way + r.gap) < 2.0 * r.area
            && best.as_ref().is_none_or(|b| better(&r, b))
            && stops_short(&t, &r)
            && opens(&t, &r)
            && holds(&t, &r, beside, &mut metal)
            && !spiral(&t, &r, kerf)
            && !crossed(&t, &r)
            && r.area > 2.0 * freed_along(&t, &r, [beside, kerf], freed, &mut metal)
        {
            if !scrap_stays(&t, &r, [beside, kerf], &mut metal) {
                best = Some(r);
            } else if scrap.as_ref().is_none_or(|b| better(&r, b)) {
                scrap = Some(r);
            }
        }
        false
    });
    Bridges { holds: best, scrap }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;

    fn at(pts: &[P]) -> Option<f64> {
        let sheet = Metal {
            piece: 0,
            held: true,
            part: false,
        };
        let found = bridge(pts, 1.0, 0.7, &BTreeMap::new(), |_| Some(sheet));
        assert_eq!(found.scrap, None);
        found.holds.map(|r| r.gap)
    }

    /// A clockwise outline with a lead-in, whose last side stops at `x`, and then a lead-out.
    fn outline(x: f64) -> Vec<P> {
        vec![
            [20.0, 40.0],
            [20.0, 30.0],
            [40.0, 30.0],
            [40.0, 0.0],
            [0.0, 0.0],
            [0.0, 30.0],
            [x, 30.0],
            [10.0, 40.0],
        ]
    }

    #[test]
    fn a_missed_end_between_the_leads_is_a_bridge() {
        assert_eq!(at(&outline(18.0)), Some(2.0));
        let mut back = outline(18.0);
        back.reverse();
        assert_eq!(at(&back), Some(2.0));
        // Closed, open on purpose, and with the bridge cut away by a different cut.
        assert_eq!(at(&outline(20.0)), None);
        assert_eq!(at(&outline(19.5)), None);
        assert_eq!(at(&outline(10.0)), None);
        assert_eq!(
            bridge(&outline(18.0), 1.0, 0.7, &BTreeMap::new(), |_| None).holds,
            None
        );
    }

    #[test]
    fn a_missed_end_at_a_corner_or_in_a_circle_is_a_bridge() {
        // The start is a corner, and the last side stops 2 mm before it.
        let corner = [
            [-5.0, -5.0],
            [0.0, 0.0],
            [0.0, 30.0],
            [40.0, 30.0],
            [40.0, 0.0],
            [2.0, 0.0],
            [2.0, -8.0],
        ];
        assert_eq!(at(&corner), Some(2.0));
        for radius in [4.0, 10.0, 50.0] {
            // About 2 mm are missing, with a lead-in and a lead-out from the middle.
            let turn = TAU - 2.0 / radius;
            let mut p: Vec<P> = vec![[0.0, 0.0]];
            for k in 0..=400 {
                let w = turn * f64::from(k) / 400.0;
                p.push([radius * w.cos(), radius * w.sin()]);
            }
            p.push([0.5 * radius, -0.3 * radius]);
            let gap = at(&p).unwrap();
            assert!((1.9..=2.0).contains(&gap), "{radius}: {gap}");
        }
    }

    #[test]
    fn a_flat_lead_in_beside_a_missed_end_does_not_hide_it() {
        // The last side stops 4 mm short, and the lead-in comes over it at 20 to 90 degrees.
        for degrees in [20.0_f64, 30.0, 45.0, 90.0] {
            let (s, c) = degrees.to_radians().sin_cos();
            let mut p = outline(16.0);
            p[0] = [20.0 - 12.0 * c, 30.0 + 12.0 * s];
            p[7] = [16.0, 22.0];
            assert!(at(&p).is_some(), "{degrees}");
        }
    }

    #[test]
    fn slots_on_purpose_are_no_bridge() {
        // A U and a zigzag with sides 3 mm apart, with leads.
        let u = [
            [-9.0, -9.0],
            [0.0, 0.0],
            [60.0, 0.0],
            [60.0, 3.0],
            [0.0, 3.0],
            [-9.0, 12.0],
        ];
        assert_eq!(at(&u), None);
        // The tongue is wider at its tip.
        for wider in [1.0, 2.0, 5.0] {
            let mut u = u;
            u[2][1] = -wider;
            u[3][1] = 3.0 + wider;
            assert_eq!(at(&u), None, "{wider}");
        }
        let mut zigzag = vec![[-9.0, -9.0]];
        for k in 0..6 {
            let sides = if k % 2 == 1 { [60.0, 0.0] } else { [0.0, 60.0] };
            zigzag.extend(sides.map(|x| [x, 3.0 * f64::from(k)]));
        }
        zigzag.push([-9.0, 30.0]);
        assert_eq!(at(&zigzag), None);
        // A straight slot whose leads are both on one side.
        assert_eq!(
            at(&[[0.0, 8.0], [3.0, 0.0], [15.0, 0.0], [18.0, 8.0]]),
            None
        );
    }

    #[test]
    fn a_spiral_is_no_bridge() {
        for (inner, turns) in [
            (12.0, 1.0),
            (12.0, 1.02),
            (12.0, 1.05),
            (12.0, 1.15),
            (12.0, 1.25),
            (10.0, 2.0),
            (12.0, 3.3),
            (20.0, 5.0),
        ] {
            let mut p: Vec<P> = vec![[0.0, 0.0]];
            for k in 0..=400 {
                let w = TAU * turns * f64::from(k) / 400.0;
                let r = inner + 3.0 * w / TAU;
                p.push([r * w.cos(), r * w.sin()]);
            }
            assert_eq!(at(&p), None, "{inner} {turns}");
            p.push([30.0, 30.0]);
            assert_eq!(at(&p), None, "{inner} {turns}, with a lead-out");
        }
        // From the outside in, 1.95 turns 1.8 mm apart: the ends are two turns apart.
        let mut p: Vec<P> = vec![[24.0, 4.0]];
        for k in 0..=300 {
            let left = 1.95 * (1.0 - f64::from(k) / 300.0);
            let r = 8.5 + 1.85 * left;
            p.push([r * (TAU * left).cos(), r * (TAU * left).sin()]);
        }
        p.push([0.0, 0.0]);
        assert_eq!(at(&p), None);
        // Square ones: each side is 3 mm further out than the one a turn before it.
        for corners in [6_u8, 7, 14] {
            let mut p = vec![[0.0, 0.0]];
            for k in 0..corners {
                let r = 12.0 + 0.75 * f64::from(k);
                p.push([[r, -r], [r, r], [-r, r], [-r, -r]][usize::from(k) % 4]);
            }
            assert_eq!(at(&p), None, "{corners}");
        }
    }
}
