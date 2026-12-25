//! Metal that a cut leaves on the sheet in a notch of a part that came out, and the places where the
//! user says that it may stay (`--may-stay`, #182). It is scrap, or a piece that is wanted and was
//! missed at the mouth of the notch: the program is the same, so without such a place it is an error.
//! Provenance: our own rules, elementary geometry.

use gcode_sim::catalog::{f3, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::beside::Beside;
use crate::geom::{P, add, area, inside, mul};
use crate::trail::{Return, Trail};

/// Heights at which a place in the metal is looked for.
const HEIGHTS: usize = 8;

/// The metal that a cut leaves in one notch.
#[derive(Debug, Clone)]
pub struct Stay {
    /// The width of the metal that holds it (mm), and the middle of that.
    pub gap: f64,
    pub at: P,
    /// Its outline: the path between the two sides of the gap.
    ring: Vec<P>,
    /// The corners of the box round it.
    pub low: P,
    pub high: P,
    size: f64,
    /// A place in it, for the user to give.
    pub place: P,
    /// The places of the user that are in it, by their number.
    pub by: Vec<usize>,
}

impl Stay {
    pub fn new(t: &Trail, r: &Return) -> Stay {
        let ring = t.part(r);
        let ends = |from: f64, f: fn(f64, f64) -> f64| {
            [0, 1].map(|k| ring.iter().map(|p| p[k]).fold(from, f))
        };
        let at = mul(add(r.at[0], r.at[1]), 0.5);
        Stay {
            gap: r.gap,
            at,
            low: ends(f64::MAX, f64::min),
            high: ends(f64::MIN, f64::max),
            size: area(&ring).abs(),
            ring,
            place: at,
            by: Vec::new(),
        }
    }

    /// The user says that it may stay.
    pub fn may(&self) -> bool {
        !self.by.is_empty()
    }

    fn holds(&self, p: P) -> bool {
        let near = (0..2).all(|k| self.low[k] <= p[k] && p[k] <= self.high[k]);
        near && inside(p, &self.ring)
    }

    /// Places in it, the ones with the most room to both sides first.
    fn places(&self) -> Vec<P> {
        let mut out: Vec<(f64, P)> = Vec::new();
        for k in 1..HEIGHTS {
            let y = self.low[1] + (self.high[1] - self.low[1]) * k as f64 / HEIGHTS as f64;
            let next = self.ring.iter().cycle().skip(1);
            let sides = self.ring.iter().zip(next);
            let mut x: Vec<f64> = sides
                .filter(|(a, b)| (a[1] > y) != (b[1] > y))
                .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                .collect();
            x.sort_by(f64::total_cmp);
            let spans = x.as_chunks::<2>().0.iter();
            out.extend(spans.map(|[a, b]| (b - a, [(a + b) / 2.0, y])));
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        // As the text writes them.
        let round = |p: P| p.map(|v| (v * 1000.0).round() / 1000.0);
        out.into_iter().map(|(_, p)| round(p)).collect()
    }
}

/// Finds for each place of the user the metal that it is in, and for each metal a place to give.
/// `held`: the metal at a place hangs on the sheet. A place is for the smallest outline round it: a
/// larger one, with a notch of its own in it, needs its own place.
pub fn resolve(all: &mut [Beside], places: &[P], mut held: impl FnMut(P) -> bool) {
    let mut stays: Vec<&mut Stay> = all.iter_mut().flat_map(|b| &mut b.stays).collect();
    for (n, p) in places.iter().enumerate().filter(|(_, p)| held(**p)) {
        let round = stays.iter_mut().filter(|s| s.holds(*p));
        if let Some(s) = round.min_by(|a, b| a.size.total_cmp(&b.size)) {
            s.by.push(n);
        }
    }
    for k in 0..stays.len() {
        let s = &stays[k];
        let smaller = |p: P| {
            let mut others = stays.iter();
            others.any(|o| o.size < s.size && o.holds(p))
        };
        let mut found = s.places().into_iter();
        if let Some(p) = found.find(|p| s.holds(*p) && held(*p) && !smaller(*p)) {
            stays[k].place = p;
        }
    }
}

/// What to say about the metal that the cut number `n` leaves. `loose`: the cut parts a piece all the
/// same, so it is no error, as for each piece that such a cut leaves (`checks.rs`).
pub fn finding(n: usize, s: &Stay, loose: bool) -> (Severity, &'static str, String) {
    let [x0, y0, x1, y1] = [s.low[0], s.low[1], s.high[0], s.high[1]].map(f3);
    let ([x, y], gap) = (s.at.map(f3), f3(s.gap));
    if s.may() {
        let text = tr!(
            "sheet.stays.may_stay",
            n = n,
            x0 = x0,
            y0 = y0,
            x1 = x1,
            y1 = y1,
            gap = gap,
            x = x,
            y = y
        );
        return (Severity::Warning, "open-cut", text);
    }
    let [px, py] = s.place.map(f3);
    let text = tr!(
        "sheet.stays.left_behind",
        n = n,
        x0 = x0,
        y0 = y0,
        x1 = x1,
        y1 = y1,
        gap = gap,
        x = x,
        y = y,
        px = px,
        py = py
    );
    let severity = if loose {
        Severity::Warning
    } else {
        Severity::Error
    };
    (severity, "not-closed", text)
}

/// A warning for each place of the user that is in no such metal: it changes nothing.
pub fn unused(places: &[P], all: &[Beside]) -> Vec<Issue> {
    let used = |n: usize| all.iter().flat_map(|b| &b.stays).any(|s| s.by.contains(&n));
    let left = places.iter().enumerate().filter(|(n, _)| !used(*n));
    left.map(|(_, p)| Issue {
        line: 0,
        severity: Severity::Warning,
        rule: "may-stay",
        text: tr!("sheet.stays.place_unused", x = f3(p[0]), y = f3(p[1])),
    })
    .collect()
}
