//! What leaves the pieces in the sheet on purpose: tabs, and laser cuts that only mark (#25, #26).
//! Provenance: our own rules, from how sheet cutting works in general.

use gcode_sim::issue::{Issue, Severity};

use crate::cuts::Cut;
use crate::geom::{P, dist, dot, unit};
use crate::join::Effect;
use crate::ring::nearest;

/// The text for a cut that stops `metal` mm before its own path, within the user's `--tabs`.
pub fn text(cut: usize, metal: f64) -> String {
    format!(
        "cut {cut} leaves a tab of {:.3} mm: the piece stays on the sheet, and is not in the list of parts",
        metal.max(0.0)
    )
}

/// How far (mm) an end of the cut is from its own path, when it stops before it: the path must lie
/// ahead of that end, within 75 degrees of its direction. The other long side of a narrow part lies
/// beside the end, not ahead of it. `reach`: the farthest that counts.
pub fn stops_short(c: &Cut, reach: f64) -> Option<f64> {
    let mut rev = c.pts.clone();
    rev.reverse();
    let mut best = None::<f64>;
    for p in [&c.pts, &rev] {
        let [from, next, ..] = p[..] else { continue };
        let mut along = 0.0;
        for w in p.windows(2) {
            if along > 3.0 * c.kerf {
                let q = nearest(from, w[0], w[1]);
                let d = dist(from, q);
                let far = d > c.kerf && d <= reach + ROUNDING && d < 0.25 * along;
                if far && ahead(next, from, q) && best.is_none_or(|b| d < b) {
                    best = Some(d);
                }
            }
            along += dist(w[0], w[1]);
        }
    }
    best
}

/// The numbers of a program are rounded, so a gap of just the tab's width counts as one (mm).
const ROUNDING: f64 = 1e-6;

/// The place `q` lies ahead of a path that goes from `before` to its end `at`.
fn ahead(before: P, at: P, q: P) -> bool {
    dot(unit(before, at), unit(at, q)) > 75.0_f64.to_radians().cos()
}

/// Each end of the cut `k` has the end of another cut ahead of it, within `reach` (mm): it is one
/// of the cuts of a contour with tabs between them.
pub fn between_tabs(cuts: &[Cut], k: usize, reach: f64) -> bool {
    let p = &cuts[k].pts;
    let n = p.len();
    n > 1
        && [(p[1], p[0]), (p[n - 2], p[n - 1])]
            .iter()
            .all(|(before, at)| {
                let others = cuts
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| *i != k && !c.values.mark);
                others
                    .flat_map(|(_, c)| [c.pts.first(), c.pts.last()])
                    .flatten()
                    .any(|q| dist(*at, *q) <= reach + ROUNDING && ahead(*before, *at, *q))
            })
}

/// The issues of the cuts that only mark the sheet, and one note for all of them.
pub fn marks(cuts: &[Cut], effects: &[Effect]) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut list = cuts.iter().zip(effects).enumerate();
    let mut first = None;
    let mut count = 0;
    for (k, (c, e)) in list.by_ref().filter(|(_, (c, _))| c.values.mark) {
        let n = k + 1;
        first = first.or(Some(c.lines[0]));
        count += 1;
        if e.in_loose {
            out.push(Issue {
                line: c.lines[0],
                severity: Severity::Error,
                rule: "cut-after-drop",
                text: format!(
                    "cut {n} marks a piece that earlier cuts already let go: it may have moved or dropped; mark it first"
                ),
            });
        } else if e.nothing {
            out.push(Issue {
                line: c.lines[0],
                severity: Severity::Warning,
                rule: "cuts-nothing",
                text: format!("cut {n} marks nothing: it is off the sheet or on earlier cuts"),
            });
        }
    }
    if let Some(line) = first {
        out.push(Issue {
            line,
            severity: Severity::Note,
            rule: "mark",
            text: format!(
                "{count} runs of the beam are under --cut-power: they mark the sheet and cut no edge"
            ),
        });
    }
    out
}
