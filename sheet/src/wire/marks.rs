//! What is loose at each stop of the program, kept on the grid: at a stop the operator takes a loose
//! slug out, so later passes and rapids go through air there; a loose part can be fixed in its place.
//! Provenance: our own code.

use std::collections::{BTreeSet, HashMap};

use crate::field::{Field, NEVER, Node, Sheet, T};

/// The first stop at which a point was in a loose piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// The number of the stop, from 0.
    pub stop: usize,
    /// The piece was a slug or waste: from this stop on it is gone.
    pub out: bool,
}

impl Mark {
    fn code(self) -> u32 {
        (self.stop as u32) << 1 | u32::from(self.out)
    }

    fn read(code: u32) -> Option<Mark> {
        (code != NEVER).then_some(Mark {
            stop: (code >> 1) as usize,
            out: code & 1 == 1,
        })
    }
}

/// The marks of a grid: one for each point of a kept tile, one for each tile that no cut passes.
#[derive(Debug, Clone, Default)]
pub struct Marks {
    points: Vec<u32>,
    tiles: HashMap<u32, u32>,
    /// The stops at which a piece was loose for the first time.
    pub fresh: BTreeSet<usize>,
}

impl Marks {
    /// The tile `t` gets points of its own, in the place `slot`.
    pub fn split(&mut self, t: u32, slot: usize) {
        if let Some(m) = self.tiles.remove(&t) {
            self.grow((slot + 1) * T * T);
            self.points[slot * T * T..(slot + 1) * T * T].fill(m);
        }
    }

    /// The point with this index was in a slug that is out.
    pub fn out(&self, at: usize) -> bool {
        let code = self.points.get(at).copied().unwrap_or(NEVER);
        Mark::read(code).is_some_and(|m| m.out)
    }

    fn grow(&mut self, n: usize) {
        if self.points.len() < n {
            self.points.resize(n, NEVER);
        }
    }

    fn none(&self) -> bool {
        self.fresh.is_empty()
    }
}

impl Field {
    pub fn mark(&self, n: Node) -> Option<Mark> {
        if self.marks.none() || !self.on_sheet(n) {
            return None;
        }
        let code = match self.index(n) {
            Some(i) => self.marks.points.get(i).copied(),
            None => self.marks.tiles.get(&self.place(n).0).copied(),
        };
        code.and_then(Mark::read)
    }

    /// The point was in a slug that is out after the first `stops` stops.
    pub fn is_out(&self, n: Node, stops: usize) -> bool {
        self.mark(n).is_some_and(|m| m.out && m.stop < stops)
    }

    /// Marks a point, or its whole tile when no cut passes the tile. The first mark stays.
    pub(super) fn set_mark(&mut self, n: Node, m: Mark) {
        if self.mark(n).is_some() {
            return;
        }
        match self.index(n) {
            Some(i) => {
                self.marks.grow(self.edge.len());
                self.marks.points[i] = m.code();
            }
            None => {
                let t = self.place(n).0;
                self.marks.tiles.insert(t, m.code());
            }
        }
        self.marks.fresh.insert(m.stop);
    }

    /// The tiles `from` to `to` (both included) as a grid of their own, in the state of now.
    pub(super) fn window(&self, from: [usize; 2], to: [usize; 2]) -> Field {
        let tiles = [0, 1].map(|k| to[k] - from[k] + 1);
        let last = [0, 1].map(|k| self.last[k].min((to[k] + 1) * T - 1) - from[k] * T);
        let corner = from.map(|t| (t * T) as i64);
        let end = [0, 1].map(|k| corner[k] + last[k] as i64);
        let mut w = Field {
            sheet: Sheet {
                min: self.point((corner[0], corner[1])),
                max: self.point((end[0], end[1])),
            },
            last,
            step: self.step,
            tiles,
            kept: HashMap::new(),
            edge: Vec::new(),
            first: Vec::new(),
            steps: Vec::new(),
            room: self.room,
            marks: Marks::default(),
        };
        for y in 0..tiles[1] {
            for x in 0..tiles[0] {
                let t = (from[1] + y) * self.tiles[0] + from[0] + x;
                if let Some(slot) = self.kept.get(&(t as u32)) {
                    let of = slot * T * T..(slot + 1) * T * T;
                    w.kept.insert((y * tiles[0] + x) as u32, w.kept.len());
                    w.edge.extend_from_slice(&self.edge[of.clone()]);
                    w.first.extend_from_slice(&self.first[of]);
                }
            }
        }
        w
    }
}
