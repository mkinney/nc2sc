//! The checks of a wire EDM program against the pieces it leaves: a path that does not close, a
//! pass on a part that already dropped, a slug that is still there, the offset on the wrong side,
//! a rapid through the work, and the start holes. The rules and their limits:
//! docs/decisions/28-wire-edm.md.
//! Provenance: our own rules, from what the pieces show; no control's rule is among them.

use gcode_sim::catalog::{f2, f3, t, tr};
use gcode_sim::issue::{Issue, Severity};

use super::look::{Seen, blocked};
use super::{Pass, Wired};
use crate::cuts::Cut;
use crate::field::{Field, Sheet};
use crate::geom::P;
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
    pub sheet: &'a Sheet,
    /// The user gave the size of the workpiece.
    pub sheet_given: bool,
    pub offset_path: bool,
}

/// The issues of the checks, in no order.
struct Say(Vec<Issue>);

impl Say {
    fn say(&mut self, severity: Severity, line: usize, rule: &'static str, text: String) {
        self.0.push(Issue {
            line,
            severity,
            rule,
            text,
        });
    }
}

fn list(of: &[usize]) -> String {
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
    dropped(c, &mut out);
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
        let (severity, text) = if c.sheet_given {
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
        let stays = 1.0 - ring.share(c.pieces, Kind::Scrap);
        let falls = 1.0 - ring.share(c.pieces, Kind::Sheet);
        if stays > 0.2 && falls > 0.2 {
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
    // The passes up to the last one that lets a piece go belong to it: a lead-in with a condition
    // of its own, or a skim before the last cut.
    let after = of
        .clone()
        .rev()
        .find(|k| c.effects[*k].parts)
        .map_or(of.start, |k| k + 1);
    let left: Vec<usize> = (after..of.end).filter(|k| new(*k)).collect();
    let longest = |a: &usize, b: &usize| c.cuts[*a].length().total_cmp(&c.cuts[*b].length());
    let Some(k) = left.into_iter().max_by(longest) else {
        return;
    };
    let cut = &c.cuts[k];
    // A later pass goes on along the same piece and lets it go.
    let later = c.seen[k].beside.iter().find_map(|(p, way)| {
        let by = c.pieces[*p].freed_by_cut?;
        (by > k + 1 && *way > 4.0 * cut.kerf).then_some((by, *p))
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
    match back {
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

/// The pass `k` cuts along the piece, and nearly all it passes was cut before: a skim of it.
fn skims(c: &Case, k: usize, piece: usize) -> bool {
    let (cut, s) = (&c.cuts[k], &c.seen[k]);
    let way = s.beside.get(&piece).copied().unwrap_or(0.0);
    way > 4.0 * cut.kerf && s.taken < 0.3 * cut.length() * cut.kerf
}

/// What fell out, and the passes after it.
fn dropped(c: &Case, out: &mut Say) {
    let passes = &c.wired.passes;
    let mut loose: Vec<usize> = Vec::new();
    for (k, e) in c.effects.iter().enumerate() {
        let line = c.cuts[k].lines[0];
        let freed = |kind: Kind| {
            let mut all = c.pieces.iter().enumerate();
            all.find(move |(_, p)| p.kind == kind && p.freed_by_cut == Some(k + 1))
                .map(|(n, _)| n)
        };
        let by: Vec<Kind> = c.seen[k].beside.keys().map(|p| c.pieces[*p].kind).collect();
        if e.parts && by.len() > 1 && by.iter().all(|k| *k == Kind::Sheet) {
            let text = tr!("sheet.wire.check.cut_in_two", n = k + 1);
            out.say(Severity::Warning, line, "cut-in-two", text);
        }
        if e.in_own {
            let text = tr!("sheet.wire.check.goes_on_in_part", n = k + 1);
            out.say(Severity::Error, line, "cut-after-drop", text);
        }
        // A part that an earlier pass let go, and that this one goes along or into.
        let gone = c.pieces.iter().enumerate().find_map(|(n, p)| {
            let by = p.freed_by_cut.filter(|by| *by <= k)?;
            let into = e.in_loose && c.seen[k].beside.contains_key(&n);
            (p.kind == Kind::Part && (into || skims(c, k, n))).then_some((by, p))
        });
        if let Some((by, p)) = gone {
            // At a stop the operator can have fixed the part in its place.
            let held = passes[k].stops > passes[by - 1].stops;
            let (severity, text) = if held {
                (
                    Severity::Warning,
                    tr!(
                        "sheet.wire.check.after_drop_and_stop",
                        n = k + 1,
                        piece = p.name,
                        by = by
                    ),
                )
            } else {
                (
                    Severity::Error,
                    tr!(
                        "sheet.wire.check.after_drop",
                        n = k + 1,
                        piece = p.name,
                        by = by
                    ),
                )
            };
            out.say(severity, line, "cut-after-drop", text);
        } else if e.in_loose && !e.in_own && passes[k].fresh {
            let text = tr!("sheet.wire.check.starts_in_loose", n = k + 1);
            out.say(Severity::Error, line, "cut-after-drop", text);
        }
        let falls = freed(Kind::Scrap).or(freed(Kind::Part));
        if falls.is_some()
            && passes
                .get(k + 1)
                .is_some_and(|p| p.stops == passes[k].stops)
        {
            loose.push(k);
        }
    }
    if let Some(k) = loose.first() {
        let text = tr!("sheet.wire.check.no_stop", passes = list(&loose));
        out.say(Severity::Warning, c.cuts[*k].lines[1], "slug-drop", text);
    }
}

/// The side of the offset, and a path that ends in what stays.
fn sides(c: &Case, out: &mut Say) {
    let mut plain = Vec::new();
    for (k, (cut, s)) in c.cuts.iter().zip(c.seen).enumerate() {
        if s.wrong > s.right {
            let text = tr!("sheet.wire.check.wrong_side", n = k + 1);
            out.say(Severity::Error, cut.lines[0], "kerf-wrong-side", text);
        }
        // The wire goes back to where it came from, or to the edge.
        let first = c.wired.passes.iter().zip(c.seen);
        let mut first = first.filter(|(p, _)| p.thread == c.wired.passes[k].thread);
        let start = first.next().and_then(|(_, s)| s.start.as_ref());
        let slug = start.is_some_and(|r| r.within(c.pieces, Kind::Scrap));
        let part = s.end.within(c.pieces, Kind::Part);
        if part || slug && s.end.within(c.pieces, Kind::Sheet) {
            let text = tr!("sheet.wire.check.ends_in_part", n = k + 1);
            out.say(Severity::Error, cut.lines[1], "lead-out-in-part", text);
        }
        if !cut.offset() && c.effects[k].parts && cut.kerf > 0.0 {
            plain.push(k);
        }
    }
    if let Some(k) = plain.first()
        && !c.offset_path
    {
        let text = tr!("sheet.wire.check.no_offset", passes = list(&plain));
        let line = c.cuts[*k].lines[0];
        out.say(Severity::Warning, line, "no-kerf-offset", text);
    }
}

fn size(cut: &Cut) -> [f64; 2] {
    [0, 1].map(|k| {
        let of = cut.pts.iter().map(|p| p[k]);
        of.clone().fold(f64::MIN, f64::max) - of.fold(f64::MAX, f64::min)
    })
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
}

/// Where the kerf width of a pass comes from, when that can be wrong.
fn widths(c: &Case, out: &mut Say) {
    let passes = &c.wired.passes;
    if let Some(p) = passes.iter().find(|p| p.derived) {
        let text = t("sheet.wire.check.width_from_offset").into();
        out.say(Severity::Note, p.line, "kerf-width", text);
    }
    // An offset under a quarter of the kerf is one for the wear, on a path that the CAM moved.
    let into = (0..passes.len()).find(|k| {
        let (by, half) = (passes[*k].offset, c.cuts[*k].kerf / 2.0);
        by > half / 2.0 && by < half - 0.001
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
