//! The checks of a wire EDM program against the pieces it leaves: a path that does not close, a
//! pass on a part that already dropped, a slug that is still there, the offset on the wrong side,
//! a rapid through the work, and the start holes. The rules and their limits:
//! docs/decisions/28-wire-edm.md.
//! Provenance: our own rules, from what the pieces show; no control's rule is among them.

use std::collections::BTreeSet;

use gcode_sim::catalog::{f2, f3, t, tr};
use gcode_sim::issue::{Issue, Severity};

use super::drops;
use super::laps;
use super::look::{Seen, blocked};
use super::slits;
use super::stops::around;
use super::{Pass, Wired};
use crate::cuts::Cut;
use crate::field::{Field, Sheet};
use crate::geom::{P, area, dist};
use crate::join::Effect;
use crate::pieces::{Kind, Piece};
use crate::ring::leaves_sheet;

/// Everything that the checks read.
pub struct Case<'a> {
    pub cuts: &'a [Cut],
    pub wired: &'a Wired,
    pub seen: &'a [Seen],
    pub effects: &'a [Effect],
    pub pieces: &'a [Piece],
    /// For each piece, the first stop at which it was loose.
    pub loose_at: &'a [Option<usize>],
    /// The stops at which a piece was loose for the first time.
    pub fresh: &'a BTreeSet<usize>,
    pub sheet: &'a Sheet,
    /// The user gave the size of the workpiece.
    pub sheet_given: bool,
    pub offset_path: bool,
}

/// The issues of the checks, in no order.
pub(super) struct Say(Vec<Issue>);

impl Say {
    pub(super) fn say(
        &mut self,
        severity: Severity,
        line: usize,
        rule: &'static str,
        text: String,
    ) {
        self.0.push(Issue {
            line,
            severity,
            rule,
            text,
        });
    }
}

pub(super) fn list(of: &[usize]) -> String {
    let some: Vec<String> = of.iter().take(20).map(|k| (k + 1).to_string()).collect();
    let more = if of.len() > 20 { ", ..." } else { "" };
    format!("{}{more}", some.join(", "))
}

pub fn check(f: &Field, c: &Case) -> Vec<Issue> {
    let mut out = Say(Vec::new());
    rapids(f, c, &mut out);
    starts(c, &mut out);
    for chain in c.wired.passes.chunk_by(|a, b| a.chain == b.chain) {
        let from = chain
            .first()
            .and_then(|p| c.wired.passes.iter().position(|q| q == p));
        if let Some(from) = from {
            closed(c, from..from + chain.len(), &mut out);
        }
    }
    drops::dropped(c, &mut out);
    sides(c, &mut out);
    order(c, &mut out);
    widths(c, &mut out);
    out.0
}

fn rapids(f: &Field, c: &Case, out: &mut Say) {
    for r in &c.wired.rapids {
        let way = blocked(f, r);
        if way <= 4.0 * f.cell() {
            continue;
        }
        // Without the size of the workpiece, the wire may be past its edge.
        let (severity, text) = if r.perhaps {
            (
                Severity::Warning,
                tr!("sheet.wire.check.rapid_by_hand", way = f2(way)),
            )
        } else if c.sheet_given {
            (
                Severity::Error,
                tr!("sheet.wire.check.rapid_in_work", way = f2(way)),
            )
        } else {
            (
                Severity::Warning,
                tr!("sheet.wire.check.rapid_perhaps_in_work", way = f2(way)),
            )
        };
        out.say(severity, r.line, "rapid-with-wire", text);
    }
}

/// The start holes that the workpiece needs, and the ones on the edge of what stays.
fn starts(c: &Case, out: &mut Say) {
    let mut holes: Vec<P> = Vec::new();
    let mut line = 0;
    for (p, s) in c.wired.passes.iter().zip(c.seen).filter(|(p, _)| p.fresh) {
        let Some(ring) = &s.start else { continue };
        if holes.is_empty() {
            line = p.line;
        }
        holes.push(p.start);
        // Beside a punch both the workpiece and the piece between two leads are waste.
        let mut of = c.wired.passes.iter().zip(c.seen);
        let punch = of.any(|(q, s)| {
            let mut by = s.beside.keys();
            q.thread == p.thread && by.any(|n| c.pieces[*n].kind == Kind::Part)
        });
        let kept = if punch { Kind::Part } else { Kind::Sheet };
        let stays = ring.share(c.pieces, kept);
        if !ring.none() && stays > 0.2 && stays < 0.8 {
            let text = tr!(
                "sheet.wire.check.start_on_edge",
                x = f3(p.start[0]),
                y = f3(p.start[1])
            );
            out.say(Severity::Error, p.line, "start-on-edge", text);
        }
    }
    if holes.is_empty() {
        return;
    }
    let mut at: Vec<String> = holes
        .iter()
        .take(20)
        .map(|h| format!("X{} Y{}", f3(h[0]), f3(h[1])))
        .collect();
    if holes.len() > 20 {
        at.push("...".into());
    }
    let text = tr!("sheet.wire.check.start_holes", places = at.join(", "));
    out.say(Severity::Note, line, "start-hole", text);
}

/// The path without what is off the workpiece at its start and at its end: a wire often comes in
/// from the edge.
fn inner<'a>(pts: &'a [P], sheet: &Sheet) -> &'a [P] {
    let on = |p: &P| (0..2).all(|k| p[k] >= sheet.min[k] && p[k] <= sheet.max[k]);
    match (pts.iter().position(on), pts.iter().rposition(on)) {
        (Some(a), Some(b)) => &pts[a..=b],
        _ => &[],
    }
}

/// The passes `of` follow each other with no rapid: does what they cut come free?
fn closed(c: &Case, of: std::ops::Range<usize>, out: &mut Say) {
    let new = |k: usize| c.seen[k].taken > 0.3 * c.cuts[k].length() * c.cuts[k].kerf;
    let known = |k: usize| c.cuts[k].kerf > 0.0;
    for k in of.clone() {
        let cut = &c.cuts[k];
        if known(k) && leaves_sheet(inner(&cut.pts, c.sheet), cut.kerf, c.sheet) {
            let text = tr!("sheet.wire.check.leaves_work", n = k + 1);
            out.say(Severity::Error, cut.lines[0], "off-sheet", text);
        }
    }
    // A pass with no known width takes nothing, and has its own error.
    if !of.clone().all(known) {
        return;
    }
    if of.clone().all(|k| c.effects[k].nothing) {
        let all: Vec<usize> = of.clone().collect();
        let text = tr!("sheet.wire.check.takes_nothing", n = list(&all));
        let line = c.cuts[of.start].lines[0];
        out.say(Severity::Warning, line, "cuts-nothing", text);
        return;
    }
    if slits::open(c, of.clone(), out) || not_whole(c, of.clone(), out) {
        return;
    }
    // The passes up to the last one that lets a piece go belong to it: a lead-in with a condition
    // of its own, or a skim before the last cut.
    let after = of
        .clone()
        .rev()
        .find(|k| c.effects[*k].parts)
        .map_or(of.start, |k| k + 1);
    let lead = |k: usize| after > of.start && k >= after && laps::only_leads(&c.cuts[k]);
    let left = (after..of.end).filter(|k| new(*k) && !lead(*k));
    let longest = |a: &usize, b: &usize| c.cuts[*a].length().total_cmp(&c.cuts[*b].length());
    let Some(k) = left.max_by(longest) else {
        return;
    };
    let cut = &c.cuts[k];
    // A later pass goes on along the same piece and lets it go.
    let later = c.seen[k].runs.iter().find_map(|(p, runs)| {
        let by = c.pieces[*p].freed_by_cut?;
        let way: f64 = runs.iter().map(|r| r[1] - r[0]).sum();
        (by > k + 1 && way > 4.0 * cut.kerf).then_some((by, *p))
    });
    if let Some((by, p)) = later {
        let text = tr!(
            "sheet.wire.check.leaves_tab",
            n = k + 1,
            piece = c.pieces[p].name,
            later = by
        );
        out.say(Severity::Note, cut.lines[1], "tab", text);
        return;
    }
    let back = cut
        .closest_return()
        .filter(|(d, along)| *d <= 5.0 * cut.kerf && *d < 0.25 * along);
    // It is closed, and nothing came free: the kerf took all that was inside of it.
    let round = area(&cut.pts).abs() > 0.01 * cut.kerf * cut.length();
    let ends = cut.pts.first().zip(cut.pts.last());
    let meet = ends.is_some_and(|(a, b)| dist(*a, *b) < cut.kerf);
    match back {
        _ if round && (meet || back.is_some_and(|(gap, _)| gap < cut.kerf)) => {
            let text = tr!("sheet.wire.check.no_slug", n = k + 1);
            out.say(Severity::Note, cut.lines[1], "no-slug", text);
        }
        Some((gap, _)) => {
            let text = tr!(
                "sheet.wire.check.does_not_close",
                n = k + 1,
                gap = f3(gap),
                kerf = f3(cut.kerf)
            );
            out.say(Severity::Error, cut.lines[1], "not-closed", text);
        }
        None => {
            let text = tr!("sheet.wire.check.open_cut", n = k + 1);
            out.say(Severity::Warning, cut.lines[1], "open-cut", text);
        }
    }
}

/// A contour that only its leads close: the piece keeps a wedge.
fn not_whole(c: &Case, of: std::ops::Range<usize>, out: &mut Say) -> bool {
    let sided = |k: &usize| c.seen[*k].wrong <= c.seen[*k].right;
    let mut found = of.filter(sided);
    let Some(k) = found.find(|k| c.seen[*k].wedge || c.seen[*k].short.is_some()) else {
        return false;
    };
    let text = match c.seen[k].short {
        Some(gap) => tr!("sheet.wire.check.stops_short", n = k + 1, gap = f3(gap)),
        None => tr!("sheet.wire.check.closed_by_lead", n = k + 1),
    };
    out.say(Severity::Error, c.cuts[k].lines[1], "not-closed", text);
    true
}

/// The side of the offset, and a path that ends in what stays.
fn sides(c: &Case, out: &mut Say) {
    let mut plain = Vec::new();
    for (k, (cut, s)) in c.cuts.iter().zip(c.seen).enumerate() {
        if s.wrong > s.right {
            let text = tr!("sheet.wire.check.wrong_side", n = k + 1);
            out.say(Severity::Error, cut.lines[0], "kerf-wrong-side", text);
        }
        // The wire goes back to where it came from, or to the edge. A pass that ends where the
        // next one goes on, with another condition, is not at its end.
        let passes = &c.wired.passes;
        let last = passes.get(k + 1).is_none_or(|p| p.chain != passes[k].chain);
        let slug = slits::from_slug(c, k);
        let part = s.end.within(c.pieces, Kind::Part);
        if last && (part || slug && s.end.within(c.pieces, Kind::Sheet)) {
            let text = tr!("sheet.wire.check.ends_in_part", n = k + 1);
            out.say(Severity::Error, cut.lines[1], "lead-out-in-part", text);
        } else if let Some(notch) = s
            .notch
            .filter(|_| s.wrong <= s.right && !c.effects[k].in_own)
        {
            let way = f2(notch.depth);
            let text = tr!("sheet.wire.check.lead_past_edge", n = k + 1, way = way);
            let severity = if notch.sure {
                Severity::Error
            } else {
                Severity::Warning
            };
            out.say(severity, cut.lines[1], "lead-out-in-part", text);
        }
        if !cut.offset() && c.effects[k].parts && cut.kerf > 0.0 {
            plain.push(k);
        }
    }
    if let Some(k) = plain.first() {
        let passes = list(&plain);
        let (severity, text) = if c.offset_path {
            let text = tr!("sheet.wire.check.edge_not_known", passes = passes);
            (Severity::Note, text)
        } else {
            let text = tr!("sheet.wire.check.no_offset", passes = passes);
            (Severity::Warning, text)
        };
        out.say(severity, c.cuts[*k].lines[0], "no-kerf-offset", text);
    }
}

fn size(cut: &Cut) -> [f64; 2] {
    let b = around(&cut.pts, 0.0);
    [0, 1].map(|k| b[1][k] - b[0][k])
}

/// The passes `a` and `b` go round the same outline with the same start hole.
fn same_outline(c: &Case, a: usize, b: usize) -> bool {
    let (p, q): (&Pass, &Pass) = (&c.wired.passes[a], &c.wired.passes[b]);
    let (s, t) = (size(&c.cuts[a]), size(&c.cuts[b]));
    let near = 2.0 * (p.offset.max(q.offset) + c.cuts[a].kerf);
    p.chain == q.chain && (0..2).all(|k| (s[k] - t[k]).abs() < near)
}

/// A skim with a larger offset than the pass before it.
fn order(c: &Case, out: &mut Say) {
    let passes = &c.wired.passes;
    for k in 1..passes.len() {
        let (a, b) = (&passes[k - 1], &passes[k]);
        let both = a.offset > 0.0 && b.offset > 0.0;
        if both && b.offset > a.offset + 1e-9 && same_outline(c, k - 1, k) {
            let text = tr!(
                "sheet.wire.check.skim_order",
                n = k + 1,
                offset = f3(b.offset),
                before = f3(a.offset)
            );
            out.say(Severity::Warning, b.line, "skim-order", text);
        }
    }
    for k in 1..passes.len() {
        let cut = &c.cuts[k];
        let new = c.seen[k].taken > 0.3 * cut.length() * cut.kerf;
        if let Some(j) = (0..k).rev().find(|j| new && beside(c, *j, k)) {
            let text = tr!("sheet.wire.check.no_skim", n = k + 1, before = j + 1);
            out.say(Severity::Warning, passes[k].line, "skim-order", text);
        }
    }
}

/// The pass `k` goes round the opening of the pass `j`, or nearly along its contour, from the same
/// start hole.
fn beside(c: &Case, j: usize, k: usize) -> bool {
    let (p, q) = (&c.wired.passes[j], &c.wired.passes[k]);
    if !c.effects[j].parts || dist(p.start, q.start) > c.cuts[k].kerf {
        return false;
    }
    let (a, b) = (around(&c.cuts[j].pts, 0.0), around(&c.cuts[k].pts, 0.0));
    let past = [0, 1].map(|n| [a[0][n] - b[0][n], b[1][n] - a[1][n]]);
    let kerf = c.cuts[k].kerf;
    let round = past.iter().flatten().all(|d| *d > -kerf);
    let near = past.iter().flatten().all(|d| d.abs() < 5.0 * kerf);
    near || round && slits::from_slug(c, j)
}

/// Where the kerf width of a pass comes from, when that can be wrong.
fn widths(c: &Case, out: &mut Say) {
    let passes = &c.wired.passes;
    if let Some(p) = passes.iter().find(|p| p.derived) {
        let text = t("sheet.wire.check.width_from_offset").into();
        out.say(Severity::Note, p.line, "kerf-width", text);
    }
    // On a path that the CAM moved, an offset under a quarter of the kerf is one for the wear.
    let into = (0..passes.len()).find(|k| {
        let (by, half) = (passes[*k].offset, c.cuts[*k].kerf / 2.0);
        by > 0.0 && by < half - 0.001 && (by > half / 2.0 || !c.offset_path)
    });
    if let Some(k) = into {
        let text = tr!(
            "sheet.wire.check.wider_than_offset",
            n = k + 1,
            kerf = f3(c.cuts[k].kerf),
            offset = f3(passes[k].offset),
            into = f3(c.cuts[k].kerf / 2.0 - passes[k].offset)
        );
        out.say(Severity::Warning, passes[k].line, "kerf-width", text);
    }
    let other = (1..passes.len()).find(|k| {
        let (a, b) = (&passes[k - 1], &passes[*k]);
        let same = c.cuts[k - 1].kerf == c.cuts[*k].kerf && !b.derived;
        same && a.condition != b.condition && same_outline(c, k - 1, *k)
    });
    if let Some(k) = other {
        let text = t("sheet.wire.check.one_width").into();
        out.say(Severity::Warning, passes[k].line, "kerf-width", text);
    }
}
