//! What is under the top piece of metal of a column, for a bar that is cut from several sides (#13): a
//! column can have air in it that a cut at another angle made. A stock that is cut from above only
//! has none of this ([`crate::dexel::Dexel::below`] is `None`). Provenance: our own geometry.

use std::collections::HashMap;

use crate::dexel::Dexel;

/// The metal of each column, from the stock's bottom up to its top.
#[derive(Debug, Clone, Default)]
pub(crate) struct Below {
    /// Where the top piece of each column ends.
    pub foot: Vec<f64>,
    /// The pieces under it, from low to high, where there are any.
    pub lower: HashMap<usize, Vec<[f64; 2]>>,
    /// The lowest that a tool passed over each column at this angle; infinite where none did. The top
    /// of the metal can be lower: a tool that ends in air leaves the piece under it as it was. A
    /// column with no metal at its middle has a level too: a corner of the bar can reach into its
    /// cell, and without the level that would still stand when the bar is seen at another angle.
    pub level: Vec<f64>,
}

impl Below {
    /// Column `k`, whose top is `old`, is cut down to `new`: the top that it then has, and how much
    /// metal that takes. `bottom` is the top of a column with no metal.
    pub fn look(&self, k: usize, old: f64, new: f64, bottom: f64) -> (f64, f64) {
        let foot = self.foot[k];
        if new > foot {
            return (new, old - new);
        }
        let mut metal = old - foot;
        for &[lo, hi] in self.lower.get(&k).into_iter().flatten().rev() {
            if new >= hi {
                return (hi, metal);
            }
            if new > lo {
                return (new, metal + hi - new);
            }
            metal += hi - lo;
        }
        (bottom, metal)
    }

    /// [`Below::look`], and the column is cut.
    pub fn cut(&mut self, k: usize, old: f64, new: f64, bottom: f64) -> (f64, f64) {
        let (top, metal) = self.look(k, old, new, bottom);
        if top <= self.foot[k] {
            // The pieces under the new top stay.
            let foot = match self.lower.get_mut(&k) {
                None => bottom,
                Some(all) => loop {
                    match all.pop() {
                        None => break bottom,
                        Some([lo, _]) if lo < top => break lo,
                        Some(_) => {}
                    }
                },
            };
            self.foot[k] = foot;
        }
        (top, metal)
    }
}

impl Dexel {
    /// Column `k` of a bar: no height over this one can hold metal in any part of its cell.
    pub(crate) fn not_passed(&self, k: usize) -> f64 {
        let level = self.below.as_ref().map_or(self.top, |b| b.level[k]);
        self.h[k].max(level).min(self.top)
    }

    /// A tool passes over column `k` of a bar at the height `z`, with metal there or not.
    pub(crate) fn passed(&mut self, k: usize, z: f64) {
        if let Some(b) = &mut self.below {
            b.level[k] = b.level[k].min(z);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_goes_through_the_air_under_the_top_piece() {
        // Metal from 0 to 4, 6 to 8 and 10 to 14; the bottom is at -2.
        let fresh = || Below {
            foot: vec![10.0],
            lower: HashMap::from([(0, vec![[0.0, 4.0], [6.0, 8.0]])]),
            level: vec![f64::INFINITY],
        };
        for (new, top, metal) in [
            (12.0, 12.0, 2.0),
            (10.0, 8.0, 4.0),
            (9.0, 8.0, 4.0),
            (8.0, 8.0, 4.0),
            (7.0, 7.0, 5.0),
            (6.0, 4.0, 6.0),
            (5.0, 4.0, 6.0),
            (1.0, 1.0, 9.0),
            (0.0, -2.0, 10.0),
            (-1.0, -2.0, 10.0),
        ] {
            let mut b = fresh();
            assert_eq!(b.look(0, 14.0, new, -2.0), (top, metal), "{new}");
            assert_eq!(b.cut(0, 14.0, new, -2.0), (top, metal), "{new}");
            // What is left is cut away whole.
            assert_eq!(b.cut(0, top, -2.0, -2.0), (-2.0, 10.0 - metal), "{new}");
        }
    }
}
