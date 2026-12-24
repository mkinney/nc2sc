//! What fell out, the passes after it, and the stops between them. The rules and their limits:
//! docs/decisions/28-wire-edm.md.
//! Provenance: our own rules, from what the pieces show; no control's rule is among them.

use gcode_sim::catalog::{f2, t, tr};
use gcode_sim::issue::Severity;

use super::check::{Case, Say, list};
use super::laps;
use crate::pieces::Kind;

/// The pass `k` cuts along the piece, and nearly all it passes was cut before: a skim of it.
fn skims(c: &Case, k: usize, piece: usize) -> bool {
    let (cut, s) = (&c.cuts[k], &c.seen[k]);
    let way = s.beside.get(&piece).copied().unwrap_or(0.0);
    way > 4.0 * cut.kerf && s.taken < 0.3 * cut.length() * cut.kerf
}

/// Something that the pass `k` let go is still loose, with no stop, when the next pass begins.
fn stays(c: &Case, k: usize) -> bool {
    // The lead-out can be a pass of its own, with another condition.
    let passes = &c.wired.passes;
    let same = |n: usize| passes.get(n).is_some_and(|p| p.chain == passes[k].chain);
    let lead = same(k + 1) && !same(k + 2) && laps::only_leads(&c.cuts[k + 1]);
    let Some(next) = passes.get(k + 1 + usize::from(lead)) else {
        return false;
    };
    let mut fell = c.pieces.iter().zip(c.loose_at);
    if fell.any(|(p, at)| p.freed_by_cut == Some(k + 1) && at.is_none_or(|j| j >= next.stops)) {
        return true;
    }
    // A later pass went through what fell: no piece of the end says that this pass let it go.
    let (from, to) = (c.wired.passes[k].stops, next.stops);
    c.effects[k].drops && c.fresh.range(from..to).next().is_none()
}

pub(super) fn dropped(c: &Case, out: &mut Say) {
    let passes = &c.wired.passes;
    let mut loose: Vec<usize> = Vec::new();
    let mut switched = None;
    for (k, e) in c.effects.iter().enumerate() {
        let line = c.cuts[k].lines[0];
        let by: Vec<Kind> = c.seen[k].beside.keys().map(|p| c.pieces[*p].kind).collect();
        if e.parts && by.len() > 1 && by.iter().all(|k| *k == Kind::Sheet) {
            let text = tr!("sheet.wire.check.cut_in_two", n = k + 1);
            out.say(Severity::Warning, line, "cut-in-two", text);
        }
        if e.in_own {
            let text = tr!("sheet.wire.check.goes_on_in_part", n = k + 1);
            out.say(Severity::Error, line, "cut-after-drop", text);
        } else if e.in_own_held {
            let text = tr!("sheet.wire.check.goes_on_after_stop", n = k + 1);
            out.say(Severity::Warning, line, "cut-after-drop", text);
        }
        let on = laps::goes_on(c, k, out);
        switched = switched.or(on.switched);
        // A part that an earlier pass let go, and that this one goes along or into.
        let gone = c.pieces.iter().enumerate().find_map(|(n, p)| {
            let by = p.freed_by_cut.filter(|by| *by <= k)?;
            let into = e.in_loose && c.seen[k].beside.contains_key(&n);
            (p.kind == Kind::Part && (into || skims(c, k, n))).then_some((by, n))
        });
        if let Some((by, n)) = gone {
            // At a stop after the drop the operator can have fixed the part in its place.
            let held = c.loose_at[n].is_some_and(|j| j < passes[k].stops);
            let piece = &c.pieces[n].name;
            let (severity, text) = if held {
                (
                    Severity::Warning,
                    tr!(
                        "sheet.wire.check.after_drop_and_stop",
                        n = k + 1,
                        piece = piece,
                        by = by
                    ),
                )
            } else {
                (
                    Severity::Error,
                    tr!(
                        "sheet.wire.check.after_drop",
                        n = k + 1,
                        piece = piece,
                        by = by
                    ),
                )
            };
            out.say(severity, line, "cut-after-drop", text);
        } else if e.in_loose && !e.in_own && passes[k].fresh {
            let text = tr!("sheet.wire.check.starts_in_loose", n = k + 1);
            out.say(Severity::Error, line, "cut-after-drop", text);
        } else if !e.in_own && e.into_loose > 2.0 * c.cuts[k].kerf {
            let text = tr!(
                "sheet.wire.check.cuts_loose",
                n = k + 1,
                way = f2(e.into_loose)
            );
            out.say(Severity::Error, line, "cut-after-drop", text);
        }
        if on.now || stays(c, k) {
            loose.push(k);
        }
    }
    if let Some(k) = loose.first() {
        let text = tr!("sheet.wire.check.no_stop", passes = list(&loose));
        out.say(Severity::Warning, c.cuts[*k].lines[1], "slug-drop", text);
    }
    optional(c, switched, out);
}

/// Only an M01 stops for a loose piece, the wire cuts on after it, and a setting of the control
/// can switch it off. `inside` is the line of such a stop with the cut in the same pass.
fn optional(c: &Case, inside: Option<usize>, out: &mut Say) {
    let stops = &c.wired.stops;
    let only = c.fresh.iter().find(|j| {
        let next = c.wired.passes.iter().find(|p| p.stops > **j);
        next.is_some_and(|p| stops[**j..p.stops].iter().all(|s| !s.sure))
    });
    let lines = only.map(|j| stops[*j].line).into_iter().chain(inside);
    if let Some(line) = lines.min() {
        let text = t("sheet.wire.check.optional_stop").into();
        out.say(Severity::Warning, line, "optional-stop", text);
    }
}
