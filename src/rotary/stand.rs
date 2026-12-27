//! What metal stands along each column of a map, after the cuts of all other angles. The cells that
//! were cut at an angle and have one height are one strip: everything over it is gone. Seen at another
//! angle, a strip takes one piece out of a column, so a column is the bar's own cross-section less
//! one piece for each strip. A floor cut at another angle is exact, a wall is right to half a cell.
//! Provenance: our own geometry.

use super::sin_cos;
use super::views::Views;
use crate::below::Below;
use crate::dexel::Dexel;

/// Cells side by side across X that were cut to one height, from the line of A (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Strip {
    pub from: f64,
    pub to: f64,
    /// Everything over this height is gone.
    pub floor: f64,
}

/// Pieces this thin (mm) are rounding.
const THIN: f64 = 1e-6;

/// The strips of the columns that were cut, for each row of cells across X.
pub(crate) fn strips(d: &Dexel, [yc, zc]: [f64; 2]) -> Vec<Vec<Strip>> {
    let Some(below) = &d.below else {
        return Vec::new();
    };
    let edge = |j: usize| d.y0 + j as f64 * d.cell - yc;
    let of = |i: usize| {
        let mut row: Vec<Strip> = Vec::new();
        for j in 0..d.ny {
            // A column that is cut through is gone below the bar too.
            let floor = match below.level[j * d.nx + i] {
                // Not passed over, or higher than the bar is.
                level if level >= d.top => continue,
                level if level <= d.bottom => f64::NEG_INFINITY,
                level => level - zc,
            };
            match row.last_mut() {
                Some(s) if s.floor == floor && s.to == edge(j) => s.to = edge(j + 1),
                _ => row.push(Strip {
                    from: edge(j),
                    to: edge(j + 1),
                    floor,
                }),
            }
        }
        row
    };
    (0..d.nx).map(of).collect()
}

/// The strips of one angle, as the column over `u` meets them.
struct Other<'a> {
    strips: &'a [Vec<Strip>],
    sin: f64,
    cos: f64,
}

impl Other<'_> {
    /// Adds the pieces of the column that are gone, within `lo` to `hi`.
    fn gone(&self, i: usize, u: f64, [lo, hi]: [f64; 2], out: &mut Vec<[f64; 2]>) {
        // The point at height w of the column is at (u c - w s, u s + w c) in the other view.
        let (s, c) = (self.sin, self.cos);
        for strip in &self.strips[i] {
            let (mut a, mut b) = (lo, hi);
            if s.abs() < 1e-9 {
                let at = u * c;
                if at < strip.from || at >= strip.to {
                    continue;
                }
            } else {
                let (p, q) = ((u * c - strip.from) / s, (u * c - strip.to) / s);
                (a, b) = (a.max(p.min(q)), b.min(p.max(q)));
            }
            if c.abs() < 1e-9 {
                if u * s < strip.floor {
                    continue;
                }
            } else {
                let at = (strip.floor - u * s) / c;
                if c > 0.0 {
                    a = a.max(at);
                } else {
                    b = b.min(at);
                }
            }
            if a < b {
                out.push([a, b]);
            }
        }
    }
}

/// Sets the top of each column of `d`, the map of `deg`, and what is below it, from the bar and from
/// the cuts of all other angles. `own` is its place in the list: a column that it has cut itself
/// starts at the height of that cut. Returns the columns whose top is a face that was cut at another angle.
pub(crate) fn stand(v: &Views, deg: f64, d: &mut Dexel, own: Option<usize>) -> Vec<bool> {
    let turned = v.turned(deg);
    let [yc, zc] = v.setup.line;
    let others: Vec<Other> = (v.list.iter().enumerate())
        .filter(|(k, view)| Some(*k) != own && view.strips.iter().any(|r| !r.is_empty()))
        .map(|(_, view)| {
            let (sin, cos) = sin_cos(v.turned(view.deg) - turned);
            Other {
                strips: &view.strips,
                sin,
                cos,
            }
        })
        .collect();
    // What a column of each row across X costs (`work.rs`), measured on loops of turns.
    let tests = |i: usize| -> usize { others.iter().map(|o| 1 + 4 * o.strips[i].len()).sum() };
    let work: Vec<u64> = (0..d.nx).map(|i| 4 + tests(i) as u64).collect();
    let cells = d.nx * d.ny;
    let level = d.below.take().map(|b| b.level);
    let mut below = Below {
        foot: vec![d.bottom; cells],
        lower: Default::default(),
        level: level.unwrap_or_else(|| vec![f64::INFINITY; cells]),
    };
    d.h.clear();
    d.h.resize(cells, d.bottom);
    let mut cut_elsewhere = vec![false; cells];
    let (mut gone, mut left) = (Vec::new(), Vec::new());
    for j in 0..d.ny {
        let u = d.centre(0, j).1 - yc;
        let bar = v.setup.bar.column(u, turned);
        for (i, cost) in work.iter().enumerate() {
            let k = j * d.nx + i;
            let Some([lo, hi]) = bar else {
                continue;
            };
            let hi = hi.min(below.level[k] - zc);
            gone.clear();
            others
                .iter()
                .for_each(|o| o.gone(i, u, [lo, hi], &mut gone));
            pieces([lo, hi], &mut gone, &mut left);
            d.work += cost;
            let Some([foot, top]) = left.pop() else {
                cut_elsewhere[k] = true;
                continue;
            };
            // With no metal over it that another angle took, the top is the bar's or this map's own.
            cut_elsewhere[k] = gone.iter().any(|g| (g[0] - top).abs() < THIN);
            d.h[k] = zc + top;
            below.foot[k] = zc + foot;
            if !left.is_empty() {
                let abs = |p: &[f64; 2]| [zc + p[0], zc + p[1]];
                below.lower.insert(k, left.iter().map(abs).collect());
            }
        }
    }
    d.below = Some(below);
    cut_elsewhere
}

/// What is left of `[lo, hi]` without the pieces in `gone`, from low to high.
fn pieces([lo, hi]: [f64; 2], gone: &mut [[f64; 2]], left: &mut Vec<[f64; 2]>) {
    left.clear();
    gone.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut from = lo;
    for &mut [a, b] in gone {
        if a - from > THIN {
            left.push([from, a]);
        }
        from = from.max(b);
    }
    if hi - from > THIN {
        left.push([from, hi]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_without_its_pieces() {
        let left = |gone: &[[f64; 2]]| {
            let mut out = Vec::new();
            pieces([-10.0, 10.0], &mut gone.to_vec(), &mut out);
            out
        };
        assert_eq!(left(&[]), [[-10.0, 10.0]]);
        assert_eq!(
            left(&[[4.0, 6.0], [-2.0, 1.0], [1.0, 2.0]]),
            [[-10.0, -2.0], [2.0, 4.0], [6.0, 10.0]]
        );
        assert_eq!(left(&[[-10.0, 3.0], [-4.0, 1.0]]), [[3.0, 10.0]]);
        assert!(left(&[[-10.0, 3.0], [3.0, 10.0]]).is_empty());
    }
}
