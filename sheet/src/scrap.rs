//! Metal that a cut leaves on the sheet in the notch of a part that came out: scrap on purpose, or a
//! piece that was wanted. The program does not say which, so the user names a place in it (#183).
//! Provenance: our own rule, docs/decisions/183-errors-again.md.

use gcode_sim::catalog::{f3, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::beside::Beside;
use crate::gap::Metal;
use crate::geom::{P, inside, seg_dist};
use crate::trail::{Return, Trail};

/// Places looked at along each side of the metal for one that is far from its edge.
const PLACES: usize = 24;

/// What a cut leaves in a notch.
#[derive(Debug, Clone)]
pub struct Scrap {
    /// The two places of the path that are near each other.
    pub at: Return,
    /// The path itself comes back near itself there, and not only an end of it.
    pub bridge: bool,
    /// A place in the metal, for the text.
    place: P,
    /// The number of the place of the user that is in it.
    pub allowed: Option<usize>,
}

impl Scrap {
    /// `stay`: the places of the user. `metal` says what is at a place after the last cut.
    pub fn new(
        t: &Trail,
        at: &Return,
        bridge: bool,
        stay: &[P],
        metal: &mut impl FnMut(P) -> Option<Metal>,
    ) -> Scrap {
        let mut ring = vec![at.at[0]];
        let points = t.points(at.from, at.from + at.way);
        ring.extend(points.iter().filter_map(|way| t.place(*way)));
        ring.push(at.at[1]);
        // On the sheet, not in the kerf or in a slug.
        let mut held = |q: P| inside(q, &ring) && metal(q).is_some_and(|m| m.held);
        let allowed = stay.iter().position(|q| held(*q));
        let place = deepest(&ring, held).unwrap_or(at.at[0]);
        Scrap {
            at: *at,
            bridge,
            place,
            allowed,
        }
    }

    /// What to say about it for cut `n`. `end`: an end of the cut stops that near its path.
    pub fn finding(&self, n: usize, end: bool) -> (Severity, &'static str, String) {
        let gap = f3(self.at.gap);
        let [x, y] = self.place.map(f3);
        if self.allowed.is_some() {
            let text = tr!(
                "sheet.checks.cut_scrap_allowed",
                n = n,
                gap = gap,
                x = x,
                y = y
            );
            (Severity::Warning, "open-cut", text)
        } else if self.bridge || end {
            let text = tr!(
                "sheet.checks.cut_leaves_metal",
                n = n,
                gap = gap,
                x = x,
                y = y
            );
            (Severity::Error, "not-closed", text)
        } else {
            let text = tr!("sheet.checks.cut_leaves_scrap", n = n, gap = gap);
            (Severity::Warning, "open-cut", text)
        }
    }
}

/// The place in the metal that is farthest from the line round it, of a grid of places.
fn deepest(ring: &[P], mut held: impl FnMut(P) -> bool) -> Option<P> {
    let on = |axis: usize, f: fn(f64, f64) -> f64, from| ring.iter().map(|p| p[axis]).fold(from, f);
    let low = [0, 1].map(|k| on(k, f64::min, f64::MAX));
    let size = [0, 1].map(|k| on(k, f64::max, f64::MIN) - low[k]);
    let mut best = None::<(f64, P)>;
    for k in 0..PLACES * PLACES {
        let part = [k % PLACES, k / PLACES].map(|i| (i as f64 + 0.5) / PLACES as f64);
        // As the text gives it.
        let q = [0, 1].map(|i| ((low[i] + size[i] * part[i]) * 1000.0).round() / 1000.0);
        if !held(q) {
            continue;
        }
        let off = ring.windows(2).map(|w| seg_dist(q, w[0], w[1]));
        let off = off.fold(f64::MAX, f64::min);
        if best.is_none_or(|(d, _)| off > d) {
            best = Some((off, q));
        }
    }
    best.map(|(_, q)| q)
}

/// The places of the user that are in no metal that a cut leaves in a notch.
pub fn unused(stay: &[P], beside: &[Beside]) -> Vec<Issue> {
    let used = |k: usize| {
        let mut all = beside.iter().filter_map(|b| b.scrap.as_ref());
        all.any(|s| s.allowed == Some(k))
    };
    let spare = stay.iter().enumerate().filter(|(k, _)| !used(*k));
    spare
        .map(|(_, q)| {
            let [x, y] = q.map(f3);
            Issue {
                line: 0,
                severity: Severity::Warning,
                rule: "scrap-at",
                text: tr!("sheet.checks.scrap_at_unused", x = x, y = y),
            }
        })
        .collect()
}
