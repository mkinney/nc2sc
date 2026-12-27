//! The cross-section of the bar as it is seen from above at an angle. Provenance: our own geometry.

use serde::Serialize;

use super::sin_cos;
use crate::catalog::tr;
use crate::comments::quote;

/// The bar's cross-section, about the line of A (mm). A square bar has a flat side on top at A0.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "shape", content = "size_mm")]
pub enum Bar {
    /// The diameter.
    Round(f64),
    /// The width of a side.
    Square(f64),
}

impl Bar {
    /// `round,28` or `square,25`.
    pub fn parse(s: &str) -> Result<Bar, String> {
        let bad = || tr!("rotary.shape.takes", given = quote(s));
        let (kind, size) = s.split_once(',').ok_or_else(bad)?;
        let size = match super::numbers(size)?[..] {
            [v] if v > 0.0 => v,
            _ => return Err(bad()),
        };
        match kind.trim() {
            "round" => Ok(Bar::Round(size)),
            "square" => Ok(Bar::Square(size)),
            _ => Err(bad()),
        }
    }

    pub fn size(self) -> f64 {
        let (Bar::Round(v) | Bar::Square(v)) = self;
        v
    }

    /// The radius of the circle that the bar sweeps when A turns.
    pub fn swept(self) -> f64 {
        match self {
            Bar::Round(d) => d / 2.0,
            Bar::Square(s) => s / 2.0 * std::f64::consts::SQRT_2,
        }
    }

    /// The metal of the uncut bar over `u`, from low to high, with the bar turned by `deg` about X
    /// (right-hand rule). `u` and the heights are from the line of A.
    pub(crate) fn column(self, u: f64, deg: f64) -> Option<[f64; 2]> {
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        match self {
            Bar::Round(d) => {
                let half = (d * d / 4.0 - u * u).max(0.0).sqrt();
                (lo, hi) = (-half, half);
            }
            Bar::Square(side) => {
                let (s, c) = sin_cos(deg);
                // A point (u, w) of the view is (u c + w s, w c - u s) on the bar at A0.
                for (at, slope) in [(u * c, s), (-u * s, c)] {
                    if slope.abs() < 1e-12 {
                        if at.abs() > side / 2.0 {
                            return None;
                        }
                        continue;
                    }
                    let (a, b) = ((-side / 2.0 - at) / slope, (side / 2.0 - at) / slope);
                    lo = lo.max(a.min(b));
                    hi = hi.min(a.max(b));
                }
            }
        }
        (hi - lo > 1e-9).then_some([lo, hi])
    }

    /// How far the bar reaches above and below the line of A at this angle.
    pub(crate) fn reach(self, deg: f64) -> f64 {
        match self {
            Bar::Round(d) => d / 2.0,
            Bar::Square(side) => {
                let (s, c) = sin_cos(deg);
                side / 2.0 * (s.abs() + c.abs())
            }
        }
    }

    /// How far the point (y, z), from the line of A at A0, is outside of the bar.
    pub(crate) fn outside(self, y: f64, z: f64) -> f64 {
        match self {
            Bar::Round(d) => y.hypot(z) - d / 2.0,
            Bar::Square(side) => y.abs().max(z.abs()) - side / 2.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_bar_on_its_corner() {
        let b = Bar::Square(20.0);
        assert_eq!(b.column(3.0, 0.0), Some([-10.0, 10.0]));
        assert_eq!(b.column(10.5, 90.0), None);
        let [lo, hi] = b.column(0.0, 45.0).unwrap();
        assert!((hi - 200f64.sqrt()).abs() < 1e-9 && (lo + hi).abs() < 1e-9);
        assert!((b.reach(45.0) - b.swept()).abs() < 1e-9);
        let [_, side] = b.column(5.0, 45.0).unwrap();
        assert!((side - (200f64.sqrt() - 5.0)).abs() < 1e-9);
    }

    #[test]
    fn what_a_bar_is_called() {
        assert_eq!(Bar::parse("round,28"), Ok(Bar::Round(28.0)));
        assert_eq!(Bar::parse("square, 25.4"), Ok(Bar::Square(25.4)));
        for bad in ["28", "round", "round,0", "hex,20", "round,28,3", "square,x"] {
            assert!(Bar::parse(bad).is_err(), "{bad}");
        }
    }
}
