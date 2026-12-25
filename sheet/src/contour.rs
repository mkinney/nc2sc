//! The closed contours in the path of one cut, told from its leads by one fact: the path comes back
//! to the end of an earlier move, exactly. With that, a right contour whose lead-in runs flat into it
//! is told from a last side that cuts a loose part (#156, docs/decisions/156-flat-lead-in.md).
//! Provenance: our own rules, from how sheet cutting works in general; elementary plane geometry.

use gcode_sim::catalog::{f1, f3, tr};
use gcode_sim::issue::Severity;

use crate::cuts::Cut;
use crate::geom::{P, area, cross, dist, dot, inside, seg_dist, sub, unit};
use crate::join::Effect;
use crate::pieces::{Kind, Piece};
use crate::trail::{Trail, nearest};

/// Most steps of work for one cut; past them nothing is said, and `cut-after-drop` stays.
const MOST: usize = 50_000_000;
/// A step beside the place where a contour closes: how far from it (kerfs) no corner may be, and how
/// far at least the contour may turn one way only. A last side that is up to 1.4 kerfs too low, and
/// rises to the start at 10 degrees or more, does so within the first of the two.
const NO_CORNER: f64 = 8.0;
const ONE_WAY: f64 = 20.0;
/// A step (kerfs) in a side of the contour that can be a slip: as deep as a last side that is too low
/// and still takes the edge off a loose part.
const JOG: f64 = 1.5;
/// A turn of more than this (degrees) is a corner; the chords of an arc turn less.
const CHORD_DEG: f64 = 10.0;
/// Turns the other way that are less than this in all (degrees) are from rounded numbers.
const ROUNDED_DEG: f64 = 0.1;
/// The last piece of a lead-in at this angle or more to a side is not flat to it.
const STEEP_DEG: f64 = 60.0;
/// A corner of the start under this angle is taken as straight.
const CORNER_DEG: f64 = 20.0;

/// A closed contour of the path.
#[derive(Debug)]
struct Contour {
    /// Its points; the first one is the place where it closes, and is not said twice.
    pts: Vec<P>,
    /// The places before it where a move of the lead-in starts.
    corners: Vec<P>,
    /// The last move of the lead-in is straight.
    straight: bool,
}

#[derive(Debug)]
struct Shape {
    contours: Vec<Contour>,
    /// What the path does before, between and after them.
    leads: Vec<Vec<P>>,
}

/// How far a place may be from another one to be the same: programs round their numbers.
fn same(kerf: f64) -> f64 {
    kerf / 50.0
}

/// The contours of the cut. Each one ends where the path first comes back to the end of a move.
fn shape(c: &Cut) -> Option<Shape> {
    let p = &c.pts;
    if c.kerf <= 0.0 || p.len() < 3 || c.ends.len().saturating_mul(p.len()) > MOST {
        return None;
    }
    let mut along = vec![0.0];
    for (k, w) in p.windows(2).enumerate() {
        along.push(along[k] + dist(w[0], w[1]));
    }
    let mut ends = vec![0];
    ends.extend(c.ends.iter().copied().filter(|e| *e > 0));
    ends.dedup();
    let mut out = Shape {
        contours: Vec::new(),
        leads: Vec::new(),
    };
    // The first point after the last contour, and the place where that one closed.
    let (mut from, mut closed) = (0, None::<P>);
    for j in 0..p.len() - 1 {
        let open = &ends[ends.partition_point(|e| *e < from)..ends.partition_point(|e| *e <= j)];
        let back = open.iter().filter_map(|&a| {
            let on = dist(p[j], nearest(p[a], p[j], p[j + 1]));
            let near = seg_dist(p[a], p[j], p[j + 1]) <= same(c.kerf);
            (near && along[j] + on - along[a] > 3.0 * c.kerf).then_some((on, a))
        });
        // The first one on the way; of two in one place, the later one.
        let Some((_, a)) = back.min_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1))) else {
            continue;
        };
        let mut pts = p[a..=j].to_vec();
        if dist(p[j], p[a]) <= same(c.kerf) {
            pts.pop();
        }
        // Out and back on one line: no contour.
        if area(&pts).abs() <= c.kerf * c.kerf {
            return None;
        }
        let corners: Vec<P> = closed
            .into_iter()
            .chain(open.iter().take_while(|e| **e < a).map(|e| p[*e]))
            .collect();
        out.contours.push(Contour {
            pts,
            straight: a > 0 && ends.contains(&(a - 1)),
            corners,
        });
        let lead = closed.into_iter().chain(p[from..=a].iter().copied());
        out.leads.push(lead.collect());
        (from, closed) = (j + 1, Some(p[a]));
    }
    let last = closed.into_iter().chain(p[from..].iter().copied());
    out.leads.push(last.collect());
    (!out.contours.is_empty()).then_some(out)
}

/// The distance from `q` to the closed line.
fn off(q: P, ring: &[P]) -> f64 {
    let next = |i: usize| ring[(i + 1) % ring.len()];
    (0..ring.len())
        .map(|i| seg_dist(q, ring[i], next(i)))
        .fold(f64::MAX, f64::min)
}

impl Contour {
    fn holds(&self, p: &Piece) -> bool {
        p.outer.first().is_some_and(|q| inside(*q, &self.pts))
    }

    /// It comes near itself only where it closes, and there from another direction. A last side
    /// that runs under the first one and then back to the start does not.
    fn is_plain(&self, kerf: f64) -> bool {
        let mut round = self.pts.clone();
        round.push(self.pts[0]);
        let total: f64 = round.windows(2).map(|w| dist(w[0], w[1])).sum();
        let trail = Trail::new(&round);
        let near = 3.0 * kerf;
        if trail.any_return(
            kerf,
            near,
            |_, _| false,
            |_, _, r| r.from > near || total - r.from - r.way > near,
        ) {
            return false;
        }
        let ways = [4.0 * kerf, total - 4.0 * kerf].map(|w| trail.place(w));
        let [Some(a), Some(b)] = ways else {
            return false;
        };
        let start = self.pts[0];
        seg_dist(b, start, a) > kerf && seg_dist(a, start, b) > kerf
    }

    /// Beside the place where it closes it has no step: no corner is near that place, and the contour
    /// turns only one way there; the place itself can be a clear corner, but no small bend. That goes for the whole of the
    /// two sides that meet there. A last side that is too low goes up to the start, by its lead-out or
    /// in a slant, and there it turns back.
    fn has_no_step(&self, kerf: f64) -> bool {
        let n = self.pts.len();
        let turn = |i: usize| {
            let [a, p, b] = [i + n - 1, i, i + 1].map(|k| self.pts[k % n]);
            let (come, go) = (unit(a, p), unit(p, b));
            cross(come, go).atan2(dot(come, go)).to_degrees()
        };
        // A small bend in the place itself is a last side that slants over its whole length, up to
        // the start. In a round part it is one of many: a chord beside it turns as much.
        let (bend, chords) = (turn(0).abs(), [turn(1), turn(n - 1)].map(f64::abs));
        let round = chords.iter().any(|t| *t <= CHORD_DEG && *t >= 0.9 * bend);
        if bend > ROUNDED_DEG && bend <= CHORD_DEG && !round {
            return false;
        }
        let mut turns = vec![turn(0)];
        // From the start on, and from the end back.
        for back in [false, true] {
            let (mut way, mut side) = (0.0, true);
            for k in 1..n {
                let [i, last] = [k, k - 1].map(|k| if back { (n - k) % n } else { k });
                way += dist(self.pts[last], self.pts[i]);
                let t = turn(i);
                side &= t.abs() <= CHORD_DEG;
                if way > ONE_WAY * kerf && !side {
                    break;
                }
                if way <= NO_CORNER * kerf && !side {
                    return false;
                }
                turns.push(t);
            }
        }
        let sum = |sign: f64| turns.iter().map(|t| (sign * t).max(0.0)).sum::<f64>();
        sum(1.0).min(sum(-1.0)) <= ROUNDED_DEG
    }

    /// Somewhere two corners in a row turn back and forth, and the line behind them lies less than
    /// [`JOG`] kerfs beside the line before them. That can be a side that is too low up to there. A
    /// shape with such a small step is rare.
    fn has_jog(&self, kerf: f64) -> bool {
        let n = self.pts.len();
        let turn = |k: usize| {
            let [a, p, b] = [k + n - 1, k, k + 1].map(|k| self.pts[k % n]);
            let (come, go) = (unit(a, p), unit(p, b));
            cross(come, go).atan2(dot(come, go)).to_degrees()
        };
        // Points on a straight line are no corners.
        let bends = (0..n).map(|k| (k, turn(k)));
        let bends: Vec<(usize, f64)> = bends.filter(|(_, t)| t.abs() > ROUNDED_DEG).collect();
        (0..bends.len()).any(|i| {
            let ((a, s), (b, t)) = (bends[i], bends[(i + 1) % bends.len()]);
            let corners = s.abs() > CHORD_DEG && t.abs() > CHORD_DEG;
            let come = unit(self.pts[(a + n - 1) % n], self.pts[a]);
            let step = cross(come, sub(self.pts[b], self.pts[a])).abs();
            corners && (s + t).abs() <= CHORD_DEG && step < JOG * kerf
        })
    }

    /// Only the last move of the lead-in comes near the contour: a kerf of metal or more is left
    /// between the contour and each place before it. A side of the contour that the last side
    /// missed by less is not taken for a lead-in.
    fn has_clear_lead(&self, kerf: f64) -> bool {
        self.corners
            .iter()
            .all(|q| off(*q, &self.pts) >= 2.0 * kerf)
    }

    /// The lead-in has a corner, and then a straight piece that is flat to one of the two sides that
    /// meet where the contour closes. Such a piece can also be a first side that the last side missed:
    /// the two programs are the same path. A piece at [`STEEP_DEG`] or more to both is a lead.
    fn has_bent_lead(&self) -> bool {
        let (n, start) = (self.pts.len(), self.pts[0]);
        let Some(corner) = self.corners.last().filter(|_| self.straight) else {
            return false;
        };
        let lead = unit(*corner, start);
        let sides = [unit(self.pts[n - 1], start), unit(start, self.pts[1])];
        let flat = |s: &P| dot(lead, *s).abs() > STEEP_DEG.to_radians().cos();
        self.corners.len() > 1 && sides.iter().any(flat)
    }

    /// No place of the path is in it. The kerf of a path that stays out of the contour takes nothing
    /// from the part in it that the contour itself does not take.
    fn keeps_out(&self, path: &[P], kerf: f64, work: &mut usize) -> bool {
        path.windows(2).all(|w| {
            let steps = (dist(w[0], w[1]) / (kerf / 4.0)).ceil().max(1.0);
            *work = work.saturating_add((steps as usize).saturating_mul(self.pts.len()));
            *work <= MOST
                && (0..=steps as usize).all(|k| {
                    let t = k as f64 / steps;
                    let q = [0, 1].map(|i| w[0][i] + (w[1][i] - w[0][i]) * t);
                    !inside(q, &self.pts) || off(q, &self.pts) <= same(kerf)
                })
        })
    }
}

fn freed<'a>(e: &'a Effect, pieces: &'a [Piece]) -> impl Iterator<Item = &'a Piece> {
    let parts = pieces.iter().filter(|p| p.kind == Kind::Part);
    parts.filter(|p| e.frees.contains(&p.root))
}

/// For a cut that goes on in a part that it let go: what to say when it only ends the edge of that
/// part beside a flat lead-in. `None`: it is not known to do that, so it is an error.
pub fn flat_lead(n: usize, c: &Cut, e: &Effect, pieces: &[Piece]) -> Option<String> {
    let s = shape(c)?;
    let mut work = 0;
    for (k, a) in s.contours.iter().enumerate() {
        let others = s.contours.iter().enumerate().filter(|(i, _)| *i != k);
        let mut rest = s.leads.iter().chain(others.map(|(_, b)| &b.pts));
        if a.has_bent_lead()
            || !a.is_plain(c.kerf)
            || !a.has_no_step(c.kerf)
            || a.has_jog(c.kerf)
            || !a.has_clear_lead(c.kerf)
            || !rest.all(|path| a.keeps_out(path, c.kerf, &mut work))
        {
            return None;
        }
    }
    // Each part that comes free is in a contour of its own.
    let parts = freed(e, pieces).count();
    let held = freed(e, pieces).all(|p| s.contours.iter().any(|a| a.holds(p)));
    if !held || parts > s.contours.len() {
        return None;
    }
    let [x, y] = s.contours[0].pts[0].map(f3);
    Some(tr!("sheet.contour.flat_lead", n = n, x = x, y = y))
}

/// What else the contours of a cut show: leads that part a piece of their own, and a start at an
/// inner corner of the part. `cell`: the step of the grid (mm).
pub fn remarks(
    n: usize,
    c: &Cut,
    e: &Effect,
    pieces: &[Piece],
    cell: f64,
) -> Vec<(Severity, &'static str, String)> {
    let mut out = Vec::new();
    if freed(e, pieces).next().is_none() {
        return out;
    }
    let Some(s) = shape(c) else { return out };
    let edge = c.kerf / 2.0 + 2.0 * cell;
    // A piece as large as a contour comes from one that does not close exactly.
    let sizes = s.contours.iter().map(|a| area(&a.pts).abs());
    let most = sizes.fold(f64::MAX, f64::min) / 4.0;
    let small = freed(e, pieces).filter(|p| p.area_mm2 < most);
    for p in small.filter(|p| !s.contours.iter().any(|a| a.holds(p))) {
        // All of its outline is the edge of a lead, so no other cut has a part in it.
        let by = |q: &P| {
            let mut sides = s.leads.iter().flat_map(|l| l.windows(2));
            sides.any(|w| seg_dist(*q, w[0], w[1]) <= edge)
        };
        let points: usize = s.leads.iter().map(Vec::len).sum();
        if points.saturating_mul(p.outer.len()) <= MOST && p.outer.iter().all(by) {
            let area = f1(p.area_mm2);
            let text = tr!(
                "sheet.contour.leads_part",
                n = n,
                piece = p.name,
                area = area
            );
            out.push((Severity::Warning, "leads-cross", text));
        }
    }
    if let [a] = &s.contours[..]
        && c.ends_at_start()
        && a.corners.is_empty()
        && freed(e, pieces).any(|p| a.holds(p))
    {
        let p = &a.pts;
        let (come, go) = (unit(p[p.len() - 1], p[0]), unit(p[0], p[1]));
        let turn = cross(come, go).atan2(dot(come, go)) * area(p).signum();
        if turn < -CORNER_DEG.to_radians() {
            let [x, y] = p[0].map(f3);
            let text = tr!("sheet.contour.starts_in_notch", n = n, x = x, y = y);
            out.push((Severity::Note, "start-in-notch", text));
        }
    }
    out
}
