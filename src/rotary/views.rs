//! The bar as one height map for each angle that the program cuts at. Everything above a map, seen at
//! its angle, is gone; what is left of the bar is what no map has cut. Each map is a [`Dexel`] in the
//! work coordinates at its angle, so the sweep, the holder and the fixtures work as with 3 axes.
//! Before the tool cuts at an angle, the metal along each column is worked out again from all maps
//! (`stand.rs`). Why not voxels: docs/decisions/13-indexed-axis.md.
//! Provenance: our own code; a height map (Z-map) is public textbook knowledge.

use super::stand::{Strip, stand, strips};
use super::{SAME_DEG, Setup, one_turn, sin_cos};
use crate::catalog::tr;
use crate::dexel::{Dexel, MAX_CELLS, Stock};

/// The map of one angle.
#[derive(Debug, Clone)]
pub(crate) struct View {
    /// From 0 up to 360, as the program says it.
    pub deg: f64,
    /// `line` is set only for the columns that were cut at this angle. While the program is at another
    /// angle only the lines and the levels of the cuts are kept, 12 bytes for each column.
    pub dexel: Dexel,
    /// What was cut at this angle, for each row across X; made when the program leaves it.
    pub strips: Vec<Vec<Strip>>,
}

#[derive(Debug)]
pub(crate) struct Views {
    pub setup: Setup,
    /// [`super::Side::sign`].
    pub sign: f64,
    pub cell: f64,
    /// Every angle so far, but the map of `now` is with the run.
    pub list: Vec<View>,
    pub now: usize,
}

impl Views {
    /// The bar at A0, with its map.
    pub fn new(setup: &Setup, sign: f64, cell: f64) -> Result<(Views, Dexel), String> {
        let mut views = Views {
            setup: setup.clone(),
            sign,
            cell,
            list: Vec::new(),
            now: 0,
        };
        let first = views.fresh(0.0)?;
        views.list.push(View {
            deg: 0.0,
            dexel: empty(&first),
            strips: Vec::new(),
        });
        Ok((views, first))
    }

    /// The box around the bar at every angle. Its middle is on the line of A and it has a whole number
    /// of cells to each side of that, so that the columns of opposite angles are the same ones.
    pub fn box_mm(&self) -> Stock {
        let (r, [y, z]) = (self.setup.bar.swept(), self.setup.line);
        let half = (r / self.cell - 1e-9).ceil() * self.cell;
        Stock {
            // A hair less, so that rounding adds no column.
            min: [self.setup.ends[0], y - half, z - r],
            max: [self.setup.ends[1], y + half - self.cell * 1e-6, z + r],
        }
    }

    /// How far the bar itself is turned about X (right-hand rule) at `deg` of A.
    pub fn turned(&self, deg: f64) -> f64 {
        self.sign * deg
    }

    /// `cells` more columns fit beside the maps of the list.
    fn fits(&self, cells: usize) -> Result<(), String> {
        let kept: usize = self.list.iter().map(|v| v.dexel.nx * v.dexel.ny).sum();
        if kept + cells > MAX_CELLS {
            return Err(tr!(
                "rotary.views.too_many",
                count = self.list.len(),
                cells = MAX_CELLS
            ));
        }
        Ok(())
    }

    /// The uncut bar at an angle.
    fn fresh(&self, deg: f64) -> Result<Dexel, String> {
        let mut d = Dexel::new(&self.box_mm(), self.cell)?;
        self.fits(d.h.len())?;
        stand(self, deg, &mut d, None);
        Ok(d)
    }

    /// Puts the map of `deg` into `dex`, with the metal that is left now, and keeps the one that was
    /// there. False: it is there already.
    pub fn enter(&mut self, deg: f64, dex: &mut Dexel) -> Result<bool, String> {
        let deg = one_turn(deg);
        if same(self.list[self.now].deg, deg) {
            return Ok(false);
        }
        let (work, idle) = (dex.work, dex.idle);
        let known = self.list.iter().position(|v| same(v.deg, deg));
        if known.is_none() {
            // The map in use and the new one, which has as many columns. When they do not fit, `dex`
            // stays as it is.
            self.fits(2 * dex.nx * dex.ny)?;
        }
        self.leave(dex);
        let next = match known {
            Some(k) => {
                let held = empty(dex);
                let mut d = std::mem::replace(&mut self.list[k].dexel, held);
                stand(self, deg, &mut d, Some(k));
                *dex = d;
                k
            }
            None => {
                *dex = self.fresh(deg)?;
                self.list.push(View {
                    deg,
                    dexel: empty(dex),
                    strips: Vec::new(),
                });
                self.list.len() - 1
            }
        };
        self.now = next;
        dex.work += work;
        dex.idle += idle;
        Ok(true)
    }

    /// Keeps the map that the run has.
    pub fn leave(&mut self, dex: &mut Dexel) {
        let held = empty(dex);
        let view = &mut self.list[self.now];
        view.dexel = std::mem::replace(dex, held);
        view.strips = strips(&view.dexel, self.setup.line);
        (view.dexel.work, view.dexel.idle) = (0, 0);
        view.dexel.h = Vec::new();
        if let Some(below) = &mut view.dexel.below {
            below.foot = Vec::new();
            below.lower = Default::default();
        }
    }

    /// The map of A0 for the next program on the same bar, after [`Views::leave`] of the last one.
    pub fn restart(&mut self) -> Dexel {
        // A0 is the first of the list, always.
        self.now = 0;
        let held = empty(&self.list[0].dexel);
        let mut d = std::mem::replace(&mut self.list[0].dexel, held);
        stand(self, 0.0, &mut d, Some(0));
        d
    }

    /// The bar as it is at the end, seen at `deg`; and for each column whether its top is a face that
    /// was cut at another angle.
    pub fn seen(&self, deg: f64) -> Result<(Dexel, Vec<bool>), String> {
        let at = self.list.iter().position(|v| same(v.deg, deg));
        let mut d = match at {
            Some(k) => self.list[k].dexel.clone(),
            None => Dexel::new(&self.box_mm(), self.cell)?,
        };
        let other = stand(self, deg, &mut d, at);
        Ok((d, other))
    }

    /// The bar at A0 has metal at (x, y, z), in work coordinates.
    pub fn solid(&self, [x, y, z]: [f64; 3]) -> bool {
        let [yc, zc] = self.setup.line;
        let [a, b] = self.setup.ends;
        if x < a || x > b || self.setup.bar.outside(y - yc, z - zc) > 0.0 {
            return false;
        }
        self.list.iter().all(|v| {
            let q = self.at_angle(v.deg, [x, y, z]);
            match (&v.dexel.below, v.dexel.column(q[0], q[1])) {
                (Some(b), Some(k)) => q[2] < b.level[k] && b.level[k] > v.dexel.bottom,
                _ => true,
            }
        })
    }

    /// Where a point of the bar at A0 is when A is at `deg`.
    pub fn at_angle(&self, deg: f64, p: [f64; 3]) -> [f64; 3] {
        self.rotate(self.turned(deg), p)
    }

    /// Where a point of the bar at `deg` is at A0.
    pub fn at_zero(&self, deg: f64, p: [f64; 3]) -> [f64; 3] {
        self.rotate(-self.turned(deg), p)
    }

    fn rotate(&self, deg: f64, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let ((s, c), [yc, zc]) = (sin_cos(deg), self.setup.line);
        let (u, w) = (y - yc, z - zc);
        [x, yc + u * c - w * s, zc + u * s + w * c]
    }
}

pub(crate) fn same(a: f64, b: f64) -> bool {
    let d = one_turn(a - b);
    d.min(360.0 - d) < SAME_DEG
}

/// A map with no columns, to hold a place.
fn empty(d: &Dexel) -> Dexel {
    Dexel {
        nx: 0,
        ny: 0,
        h: Vec::new(),
        line: Vec::new(),
        below: None,
        edges: Default::default(),
        ..*d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rotary::Bar;

    #[test]
    fn an_angle_with_no_room_leaves_the_map_in_use_as_it_is() {
        let setup = Setup::new(Bar::Round(10.0), [0.0, 10.0]);
        let (mut views, mut dex) = Views::new(&setup, 1.0, 1.0).unwrap();
        // Another angle whose map takes nearly all the room.
        let mut large = empty(&dex);
        (large.nx, large.ny) = (MAX_CELLS - dex.h.len(), 1);
        views.list.push(View {
            deg: 45.0,
            dexel: large,
            strips: Vec::new(),
        });
        dex.h[0] = 1.25;
        let before = dex.h.clone();
        for deg in [90.0, 91.0, 90.0] {
            assert!(views.enter(deg, &mut dex).is_err());
            assert_eq!((views.now, views.list.len()), (0, 2));
            assert_eq!(dex.h, before);
        }
        assert_eq!(views.enter(360.0, &mut dex), Ok(false));
        assert_eq!(dex.h, before);
    }
}
