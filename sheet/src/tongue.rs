//! The metal that a cut leaves on the sheet in a notch of a part that came out: where it is, a place in
//! it that the user can give to `--may-stay`, and what is said about it (#155, #182). How it is found is
//! in gap.rs. Provenance: our own rules, elementary geometry.

use gcode_sim::catalog::{f3, tr};
use gcode_sim::issue::{Issue, Severity};

use crate::geom::{P, add, mul};
use crate::trail::{Return, Trail};

/// Heights at which a place in the metal is looked for.
const HEIGHTS: usize = 8;

/// The tongue in a notch.
#[derive(Debug, Clone, Copy)]
pub struct Tongue {
    /// The width of the bridge that holds it (mm), and the middle of that.
    pub gap: f64,
    at: P,
    /// The box round it.
    min: P,
    max: P,
    /// A place in it, for the user to give.
    place: P,
}

impl Tongue {
    /// `allowed`: a place that lets this metal stay.
    pub fn new(t: &Trail, r: &Return, allowed: impl FnMut(P) -> bool) -> Tongue {
        Tongue::in_ring(&t.round(r), r, allowed)
    }

    /// The same, when `ring` goes round the tongue.
    pub fn in_ring(ring: &[P], r: &Return, mut allowed: impl FnMut(P) -> bool) -> Tongue {
        let far =
            |f: fn(f64, f64) -> f64| [0, 1].map(|k| ring.iter().map(|p| p[k]).fold(r.at[0][k], f));
        let (min, max) = (far(f64::min), far(f64::max));
        let at = mul(add(r.at[0], r.at[1]), 0.5);
        let mut places = places(ring, min[1], max[1]).into_iter();
        Tongue {
            gap: r.gap,
            at,
            min,
            max,
            place: places.find(|p| allowed(*p)).unwrap_or(at),
        }
    }
}

/// Places inside of `ring`, the ones with the most room to both sides first, as a text writes them.
fn places(ring: &[P], low: f64, high: f64) -> Vec<P> {
    let mut out: Vec<(f64, P)> = Vec::new();
    for k in 1..HEIGHTS {
        let y = low + (high - low) * k as f64 / HEIGHTS as f64;
        let sides = ring.iter().zip(ring.iter().cycle().skip(1));
        let mut x: Vec<f64> = sides
            .filter(|(a, b)| (a[1] > y) != (b[1] > y))
            .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            .collect();
        x.sort_by(f64::total_cmp);
        let spans = x.as_chunks::<2>().0.iter();
        out.extend(spans.map(|[a, b]| (b - a, [(a + b) / 2.0, y])));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    let round = |p: P| p.map(|v| (v * 1000.0).round() / 1000.0);
    out.into_iter().map(|(_, p)| round(p)).collect()
}

/// The cut number `n` leaves this metal behind, and the user did not say that it may stay.
pub fn left_behind(n: usize, left: &Tongue) -> String {
    let [[x0, y0], [x1, y1]] = [left.min, left.max].map(|p| p.map(f3));
    let ([x, y], [px, py]) = (left.at.map(f3), left.place.map(f3));
    tr!(
        "sheet.tongue.left_behind",
        n = n,
        x0 = x0,
        y0 = y0,
        x1 = x1,
        y1 = y1,
        gap = f3(left.gap),
        x = x,
        y = y,
        px = px,
        py = py
    )
}

/// The same in the cut that goes round the part too: it can also be the scrap in an open notch.
pub fn at_mouth(n: usize, left: &Tongue) -> String {
    let [[x0, y0], [x1, y1]] = [left.min, left.max].map(|p| p.map(f3));
    let [x, y] = left.at.map(f3);
    tr!(
        "sheet.tongue.at_mouth",
        n = n,
        x0 = x0,
        y0 = y0,
        x1 = x1,
        y1 = y1,
        gap = f3(left.gap),
        x = x,
        y = y
    )
}

/// The user says that it may stay.
pub fn stays(n: usize, left: &Tongue) -> String {
    let [[x0, y0], [x1, y1]] = [left.min, left.max].map(|p| p.map(f3));
    let [x, y] = left.at.map(f3);
    tr!(
        "sheet.tongue.may_stay",
        n = n,
        x0 = x0,
        y0 = y0,
        x1 = x1,
        y1 = y1,
        gap = f3(left.gap),
        x = x,
        y = y
    )
}

/// A place that lets nothing stay is a slip: a wrong coordinate, or a program that changed.
pub fn unused(place: P) -> Issue {
    let [x, y] = place.map(f3);
    Issue {
        line: 0,
        severity: Severity::Warning,
        rule: "may-stay",
        text: tr!("sheet.tongue.place_unused", x = x, y = y),
    }
}
