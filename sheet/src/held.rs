//! Contours that tabs hold in the sheet (#25, #26). With the gaps at the tabs closed on a copy of the
//! sheet, the piece in the contour comes out, and the pierce, the leads and the kerf are checked as
//! for a contour that closes. What drops, and when, comes from the sheet as it is cut.
//! Provenance: our own rules, from how sheet cutting works in general.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use crate::cuts::Cut;
use crate::field::Field;
use crate::geom::{P, add, area, dist, dot, mul, unit};
use crate::join::{Effect, Join};
use crate::pieces::{Kind, Piece, pieces};
use crate::ring::{any_pair, nearest};

/// The gaps that the user's `--tabs` allows.
#[derive(Debug, Default)]
pub struct Held {
    /// Cuts that stop before their own path.
    pub own: BTreeMap<usize, Gap>,
    /// Such cuts that part a piece all the same: their leads cross in front of the gap.
    pub crossed: BTreeMap<usize, Gap>,
    /// Cuts with another cut's end ahead of each end of their contour: a contour in several cuts.
    pub linked: BTreeSet<usize>,
    /// A cut across each gap, and the cut of `own` that it closes.
    pub across: Vec<(Option<usize>, Cut)>,
}

/// The place where a cut stops before its own path.
#[derive(Debug, Clone)]
pub struct Gap {
    /// Its width between the two ends of the path (mm); a kerf less is metal.
    pub wide: f64,
    /// The contour without its leads, closed over the gap: its last point is its first.
    pub ring: Vec<P>,
    ends: [P; 2],
    score: i64,
}

/// The numbers of a program are rounded, so a gap of just the tab's width counts as one (mm).
pub(crate) const ROUNDING: f64 = 1e-6;

/// How well a path runs on over the gap from `at` to `to`: `out` and `back` are the directions in
/// which the two sides of the contour reach the gap. None when neither runs towards the other side
/// within 75 degrees: the other long side of a narrow part lies beside an end, not ahead of it.
fn runs_on(at: P, out: P, to: P, back: P) -> Option<i64> {
    if dist(at, to) < 1e-9 {
        return Some(2_000_000);
    }
    let over = unit(at, to);
    let (a, b) = (dot(out, over), -dot(back, over));
    // Rounded, so that places on one straight side are equal and the nearest wins.
    (a.max(b) > 75.0_f64.to_radians().cos()).then(|| ((a + b) * 1e6).round() as i64)
}

type Best<T> = Option<(i64, f64, T)>;
/// Its score, its width, and the places on the two cuts.
type Link = (i64, f64, (P, P));

fn better<T>(best: &Best<T>, score: i64, wide: f64) -> bool {
    best.as_ref()
        .is_none_or(|(s, w, _)| score > *s || score == *s && wide < *w)
}

/// The path goes straight on at both sides of the gap: it is the mouth of a notch in the contour.
/// A lead within 20 degrees of that line would run back in the kerf of its own contour.
fn is_mouth(p: &[P], i: usize, j: usize, [at, to]: [P; 2]) -> bool {
    let over = unit(to, at);
    // The directions of the path as it comes to the one side and as it leaves the other.
    let before = if to == p[i] {
        i.checked_sub(1).map(|h| unit(p[h], p[i]))
    } else {
        Some(unit(p[i], p[i + 1]))
    };
    let after = if at == p[j + 1] {
        p.get(j + 2).map(|q| unit(p[j + 1], *q))
    } else {
        Some(unit(p[j], p[j + 1]))
    };
    let straight = |d: Option<P>| d.is_some_and(|d| dot(d, over) > 20.0_f64.to_radians().cos());
    straight(before) && straight(after)
}

/// Where the cut stops before its own path, not farther than `reach`. The leads are no part of the
/// contour, so the gap can lie at any point of the path; but what lies before and after the contour
/// is not longer than the contour. `parts`: the cut parts a piece, so only leads that cross in front
/// of the gap are looked for. Both sides of such a gap end at a point of the program.
fn own(c: &Cut, reach: f64, parts: bool) -> Option<Gap> {
    let p = &c.pts;
    let mut along = vec![0.0];
    for (k, w) in p.windows(2).enumerate() {
        along.push(along[k] + dist(w[0], w[1]));
    }
    let total = along[p.len().checked_sub(1)?];
    let best: Cell<Best<(usize, usize, [P; 2])>> = Cell::new(None);
    any_pair(p, reach + ROUNDING, |i, j| {
        let (out, back) = (unit(p[j], p[j + 1]), unit(p[i + 1], p[i]));
        let ends = [
            [p[j + 1], nearest(p[j + 1], p[i], p[i + 1])],
            [nearest(p[i], p[j], p[j + 1]), p[i]],
        ];
        for [at, to] in ends {
            let wide = dist(at, to);
            let way = along[j] + dist(p[j], at) - along[i] - dist(p[i], to);
            let gap = wide > c.kerf && wide <= reach + ROUNDING && wide < 0.25 * way;
            if !gap || way <= 3.0 * c.kerf || total - way > way || is_mouth(p, i, j, [at, to]) {
                continue;
            }
            let point = |q: P, k: usize| dist(q, p[k]).min(dist(q, p[k + 1])) <= c.kerf / 4.0;
            if parts && !(point(to, i) && point(at, j)) {
                continue;
            }
            if let Some(score) = runs_on(at, out, to, back)
                && better(&best.get(), score, wide)
            {
                best.set(Some((score, wide, (i, j, [at, to]))));
            }
        }
        false
    });
    let (score, wide, (i, j, [at, to])) = best.get()?;
    let ring: Vec<P> = [to]
        .into_iter()
        .chain(p[i + 1..=j].iter().copied())
        .chain([at, to])
        .collect();
    if parts && closes_past(c, [i, j], area(&ring).abs() + 4.0 * wide * wide) {
        return None;
    }
    Some(Gap {
        wide,
        ring,
        ends: [at, to],
        score,
    })
}

/// A point of the path before the segment `i` is a point after the segment `j`, and more than `most`
/// (mm2) lies between them: the contour closes there, and the gap is a narrow place in it.
fn closes_past(c: &Cut, [i, j]: [usize; 2], most: f64) -> bool {
    (0..=i).any(|a| {
        (j + 1..c.pts.len())
            .any(|b| dist(c.pts[a], c.pts[b]) <= c.kerf / 4.0 && area(&c.pts[a..=b]).abs() > most)
    })
}

/// A place where the contour of a cut can end, before a lead of at most a third of the cut.
struct End {
    cut: usize,
    side: usize,
    at: P,
    out: P,
}

fn ends(k: usize, c: &Cut, out: &mut Vec<End>) {
    let most = c.length() / 3.0;
    let mut p = c.pts.clone();
    for side in 0..2 {
        let mut along = 0.0;
        for w in p.windows(2) {
            if along > most {
                break;
            }
            out.push(End {
                cut: k,
                side,
                at: w[0],
                out: unit(w[1], w[0]),
            });
            along += dist(w[0], w[1]);
        }
        p.reverse();
    }
}

fn across(c: &Cut, from: P, to: P) -> Cut {
    Cut {
        pts: vec![from, to],
        by: vec![0.0],
        ends: vec![1],
        ..c.clone()
    }
}

/// The gaps of at most `tab` (mm) of metal in the cuts.
pub fn held(cuts: &[Cut], effects: &[Effect], tab: f64) -> Held {
    let mut out = Held::default();
    let mut list = Vec::new();
    for (k, (c, e)) in cuts.iter().zip(effects).enumerate() {
        if e.nothing || c.values.mark || c.kerf <= 0.0 || c.pts.len() < 2 {
            continue;
        }
        if let Some(g) = own(c, tab + c.kerf, e.parts) {
            let list = if e.parts {
                &mut out.crossed
            } else {
                &mut out.own
            };
            list.insert(k, g);
        }
        if !e.parts {
            ends(k, c, &mut list);
        }
    }
    list.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    // A cut of a contour in several cuts can have a notch, or a lead opposite its own wall, that
    // looks like a gap of its own. The other cuts win when one side runs straight to each of them,
    // but not over a gap that both sides of the cut itself run straight into.
    let all = links(cuts, tab, &list);
    let score = |k: usize, side| all.get(&(k, side)).map_or(i64::MIN, |l| l.0);
    out.own.retain(|k, g| {
        let others = score(*k, 0).min(score(*k, 1));
        others < 950_000 || g.score > 1_900_000 && g.score >= others
    });
    for (k, g) in &out.own {
        let across = across(&cuts[*k], g.ends[0], g.ends[1]);
        out.across.push((Some(*k), across));
    }
    list.retain(|e| !out.own.contains_key(&e.cut));
    let links = links(cuts, tab, &list);
    for ((k, side), (_, _, (from, to))) in &links {
        out.across.push((None, across(&cuts[*k], *from, *to)));
        if *side == 1 && links.contains_key(&(*k, 0)) {
            out.linked.insert(*k);
        }
    }
    out
}

/// For each side of a cut, its best gap to an end of another cut. `list` is sorted by X.
fn links(cuts: &[Cut], tab: f64, list: &[End]) -> BTreeMap<(usize, usize), Link> {
    let mut best: BTreeMap<(usize, usize), Link> = BTreeMap::new();
    for (i, a) in list.iter().enumerate() {
        let reach = tab + cuts[a.cut].kerf + ROUNDING;
        let near = list[i + 1..]
            .iter()
            .take_while(|b| b.at[0] - a.at[0] <= reach);
        for b in near.filter(|b| b.cut != a.cut && dist(a.at, b.at) <= reach) {
            let Some(score) = runs_on(a.at, a.out, b.at, b.out) else {
                continue;
            };
            let wide = dist(a.at, b.at);
            for (e, other) in [(a, b), (b, a)] {
                let key = (e.cut, e.side);
                if better(&best.get(&key).copied(), score, wide) {
                    best.insert(key, (score, wide, (e.at, other.at)));
                }
            }
        }
    }
    best
}

/// The sheet with the gaps closed.
pub struct Closed {
    pub held: Held,
    pub field: Field,
    pub join: Join,
    pub pieces: Vec<Piece>,
    /// What each cut did, with the pieces of this sheet; the cuts across the gaps are the last.
    pub effects: Vec<Effect>,
}

/// Closes the gaps on a copy of the sheet; None when there are none. A gap whose closing parts no
/// piece is no tab. `dust` (mm2) and `sliver` (points): the smallest piece.
pub fn close(
    f: &Field,
    cuts: &[Cut],
    effects: &[Effect],
    tab: f64,
    (dust, sliver): (f64, u32),
) -> Result<Option<Closed>, String> {
    let mut held = held(cuts, effects, tab);
    if held.across.is_empty() && held.crossed.is_empty() {
        return Ok(None);
    }
    let mut field = f.clone();
    let mut all = cuts.to_vec();
    for (_, c) in &held.across {
        field.cut(all.len() as u32, c)?;
        all.push(c.clone());
    }
    let mut join = Join::new(&field);
    let (pieces, _) = pieces(&field, &mut join, dust);
    let roots: Vec<u32> = pieces.iter().map(|p| p.root).collect();
    let effects = Join::new(&field).undo(&field, &all, &roots, &[], sliver);
    for ((k, _), e) in held.across.iter().zip(&effects[cuts.len()..]) {
        if let Some(k) = k.filter(|_| !e.parts) {
            held.own.remove(&k);
        }
    }
    // The metal in the gap is a bump on the part. Beside a lead that leaves the contour slowly it
    // is the skeleton, or what falls out of a hole.
    held.crossed.retain(|_, g| {
        let middle = mul(add(g.ends[0], g.ends[1]), 0.5);
        let root = join.piece(&field, field.nearest(middle));
        // Two leads that cross at a corner can part a small piece of their own.
        let least = area(&g.ring).abs() / 4.0;
        let part = |p: &Piece| p.kind == Kind::Part && Some(p.root) == root && p.area_mm2 > least;
        pieces.iter().any(part)
    });
    Ok(Some(Closed {
        held,
        field,
        join,
        pieces,
        effects,
    }))
}

impl Closed {
    /// Which of the loose pieces are parts and which are scrap: a hole in a part that a tab holds
    /// lies in the sheet, but the piece out of it is scrap. True when one of them changes.
    pub fn sort(&mut self, loose: &mut [Piece]) -> bool {
        let mut changed = false;
        for p in loose.iter_mut().filter(|p| p.kind != Kind::Sheet) {
            let at = |q: &P| self.join.piece(&self.field, self.field.nearest(*q));
            let Some(root) = p.outer.iter().find_map(at) else {
                continue;
            };
            let kind = self.pieces.iter().find(|q| q.root == root).map(|q| q.kind);
            if let Some(kind) = kind.filter(|k| *k != p.kind) {
                p.kind = kind;
                changed = true;
            }
        }
        changed
    }
}
