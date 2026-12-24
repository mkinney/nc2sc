//! What a pass does after a piece came free in it: a second lap along the piece, or a cut on in
//! solid material. The limits are our own: docs/decisions/28-wire-edm.md.
//! Provenance: our own rules and code.

use gcode_sim::catalog::{f2, tr};
use gcode_sim::issue::Severity;

use super::check::{Case, Say};
use super::closing::point;
use super::slits;
use super::stops::Stop;
use crate::cuts::Cut;
use crate::geom::{cross, dist, dot, seg_dist, unit};
use crate::pieces::Kind;

/// A turn larger than this (radians) is a corner; an arc is many small turns.
const CORNER: f64 = 0.35;
/// A path that goes on for more than this (mm) along a loose part is a warning.
const LONG: f64 = 10.0;

/// How much of the stretches lies between two places of the path (mm).
fn between(runs: &[[f64; 2]], from: f64, to: f64) -> f64 {
    let of = runs.iter().map(|r| r[1].min(to) - r[0].max(from));
    of.filter(|w| *w > 0.0).sum()
}

/// Where the lead-out can begin (mm) when the path ends at its point number `count`: after the last
/// two corners, such as an arc and a line.
fn lead_out(cut: &Cut, count: usize) -> f64 {
    let mut corners = 0;
    for n in (1..count.saturating_sub(1)).rev() {
        let (a, b, c) = (cut.pts[n - 1], cut.pts[n], cut.pts[n + 1]);
        let (u, v) = (unit(a, b), unit(b, c));
        if cross(u, v).atan2(dot(u, v)).abs() > CORNER {
            corners += 1;
            if corners == 2 {
                return cut.way(n + 1);
            }
        }
    }
    0.0
}

/// The path is a lead only: it goes round nothing and has at most one corner.
pub(super) fn only_leads(cut: &Cut) -> bool {
    !cut.encloses() && lead_out(cut, cut.pts.len()) == 0.0
}

/// Where the wire is back at its start hole after the place `from` (mm).
fn back(c: &Case, k: usize, from: f64) -> Option<f64> {
    let (cut, start) = (&c.cuts[k], c.wired.passes[k].start);
    let mut way = 0.0;
    cut.pts.windows(2).find_map(|w| {
        way += dist(w[0], w[1]);
        (way >= from && seg_dist(start, w[0], w[1]) < cut.kerf)
            .then(|| (way - dist(start, w[1])).max(from))
    })
}

/// What a pass does with a piece that came free in it.
#[derive(Default)]
pub(super) struct On {
    /// It goes on with the loose piece beside it and no stop, so that the piece can drop on the wire.
    pub now: bool,
    /// The line of an M01 that stops for the piece: with M01 switched off, `now` would be true.
    pub switched: Option<usize>,
}

/// Tells of a second lap along a part, and of a cut into a slug.
pub(super) fn goes_on(c: &Case, k: usize, out: &mut Say) -> On {
    let (cut, e) = (&c.cuts[k], &c.effects[k]);
    let mut on = On::default();
    if e.releases.is_empty() {
        return on;
    }
    let of = c.wired.stops.iter().filter(|s| s.inside == Some(k));
    let stops: Vec<(f64, usize, &Stop)> = cut
        .stops
        .iter()
        .zip(of)
        .map(|(n, s)| (cut.way(*n), *n, s))
        .collect();
    let all = (cut.length(), cut.pts.len());
    // The lead-out of an opening goes through the slug: all that it cuts is what stays.
    let slug = slits::from_slug(c, k);
    // What of a slug is cut from `from` to `to`, without the lead-out: that one ends at the start
    // hole, or it is what comes after the last two corners.
    let into = |list: &[[f64; 2]], at: f64, from: f64, to: (f64, usize)| match back(c, k, at) {
        Some(b) => between(list, b.max(from), to.0),
        None => between(list, from, to.0.min(lead_out(cut, to.1))),
    };
    if !e.in_own && !e.in_own_held {
        // From each place where a piece came free to the next one: the last has its own lead-out.
        let mut free: Vec<f64> = e.releases.iter().map(|r| r.0).collect();
        free.sort_by(f64::total_cmp);
        let next = free.iter().skip(1).copied().chain([all.0]);
        let ways = free
            .iter()
            .zip(next)
            .map(|(at, to)| into(&e.inside, *at, *at, (to, all.1)));
        let way: f64 = ways.sum();
        if way > 2.0 * cut.kerf {
            let text = tr!("sheet.wire.check.cuts_own_slug", n = k + 1, way = f2(way));
            out.say(Severity::Error, cut.lines[0], "cut-after-drop", text);
            on.now = true;
        }
    }
    let piece = |r: &Option<u32>| r.and_then(|r| c.pieces.iter().position(|p| p.root == r));
    let none = Vec::new();
    let runs = |n: usize| c.seen[k].runs.get(&n).unwrap_or(&none);
    let quarter = |n: usize| {
        let round: f64 = c.pieces[n].outer.windows(2).map(|w| dist(w[0], w[1])).sum();
        (round / 4.0).max(4.0 * cut.kerf)
    };
    // In an inside corner where the contour ends, the wire takes the last bit beside both edges.
    let tips = &c.seen[k].tips;
    let in_tip = |s: &[f64; 2]| {
        let at = point(cut, (s[0] + s[1]) / 2.0);
        at.is_some_and(|p| tips.iter().any(|t| t.has(p)))
    };
    let solid = e.solid.iter().filter(|s| tips.is_empty() || !in_tip(s));
    let solid: Vec<[f64; 2]> = solid.copied().collect();
    // From the place where the piece came free to the next stop, the pass cuts on.
    let cuts_on = |at: f64, n: Option<usize>, to: (f64, usize)| {
        let lead = if slug { to.0 } else { lead_out(cut, to.1) };
        // A path that lets another part go is no lead-out, also when it has no corner.
        let next = e.releases.iter().any(|(way, r)| {
            let later = *way > at + 4.0 * cut.kerf && *way <= to.0;
            later && piece(r).is_some_and(|n| c.pieces[n].kind == Kind::Part)
        });
        next || between(&solid, at, to.0.min(lead)) > 2.0 * cut.kerf
            || n.is_some_and(|n| between(runs(n), at, to.0) > quarter(n))
    };
    for (at, root) in &e.releases {
        // The piece comes free a little before the wire is at the place where the path closes.
        let after = || stops.iter().filter(|s| s.0 >= *at);
        let to = after().next().map_or(all, |s| (s.0, s.1));
        let n = piece(root);
        let now = cuts_on(*at, n, to);
        on.now |= now;
        // The same with each M01 that a setting can switch off left out.
        if let Some(s) = after().next().filter(|s| !s.2.sure && !now) {
            let sure = after().find(|s| s.2.sure).map_or(all, |s| (s.0, s.1));
            let scrap = c.seen[k].slits.iter();
            let scrap = scrap.filter(|(p, _)| c.pieces[*p].kind == Kind::Scrap);
            let scrap: Vec<[f64; 2]> = scrap.map(|s| s.1).collect();
            if cuts_on(*at, n, sure) || into(&scrap, *at, s.0, sure) > 2.0 * cut.kerf {
                on.switched = on.switched.or(Some(s.2.line));
            }
        }
        // A slug is waste, and the lead-out goes back along it: no word about a short way.
        let Some(n) = n.filter(|n| c.pieces[*n].kind == Kind::Part) else {
            continue;
        };
        let (soon, late) = (between(runs(n), *at, to.0), between(runs(n), to.0, all.0));
        let name = &c.pieces[n].name;
        if soon > quarter(n) {
            let text = tr!(
                "sheet.wire.check.second_lap",
                n = k + 1,
                way = f2(soon),
                piece = name
            );
            out.say(Severity::Error, cut.lines[0], "cut-after-drop", text);
            continue;
        } else if late > quarter(n) {
            let text = tr!(
                "sheet.wire.check.second_lap_after_stop",
                n = k + 1,
                way = f2(late),
                piece = name
            );
            out.say(Severity::Warning, cut.lines[0], "cut-after-drop", text);
            continue;
        }
        if soon > 4.0 * cut.kerf {
            let text = tr!(
                "sheet.wire.check.overlap",
                n = k + 1,
                way = f2(soon),
                piece = name
            );
            let long = if soon > LONG {
                Severity::Warning
            } else {
                Severity::Note
            };
            out.say(long, cut.lines[1], "overlap", text);
        }
    }
    on
}
