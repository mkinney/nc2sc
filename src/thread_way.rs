//! The way of a thread mill to its thread and out of it (#118). In a hole it is on the wall that it
//! cuts, and a feed that comes from another wall has cut that one with no thread. The moves before
//! the full turn are looked at with the axis of the coming helix, those after it with its own.
//! Provenance: our own checks.

use std::collections::BTreeSet;

use crate::interp::Program;
use crate::thread_hole::WayOut;
use crate::threads::{Helix, SAME_AXIS_MM};

/// Where the cut in progress stands to its thread.
#[derive(Debug)]
pub(crate) enum Way {
    /// Before the full turn.
    In(WayIn),
    /// After it, in a hole.
    Out(WayOut),
}

impl Way {
    /// A piece of move `i` goes from the first point of `piece` to the second. True when it goes to
    /// another wall than the one it was at. A `straight` move is nearest to the axis at one point,
    /// mostly not at the end of a piece. The chords of an arc are looked at only at their ends: between
    /// them they are nearer to the axis than the arc.
    pub(crate) fn turns_back(&mut self, i: usize, piece: [[f64; 3]; 2], straight: bool) -> bool {
        let centre = match self {
            Way::In(w) => w.centre,
            Way::Out(w) => w.centre,
        };
        let mut back = |at| match self {
            Way::In(w) => w.turns_back(i, at),
            Way::Out(w) => w.turns_back(at),
        };
        straight && back(nearest(centre, piece)) || back(piece[1])
    }
}

/// The point of a straight piece that is nearest to the axis in X and Y.
fn nearest(centre: [f64; 2], [from, to]: [[f64; 3]; 2]) -> [f64; 3] {
    let d = [0, 1, 2].map(|a| to[a] - from[a]);
    let along = (centre[0] - from[0]) * d[0] + (centre[1] - from[1]) * d[1];
    let long = d[0] * d[0] + d[1] * d[1];
    let s = if long > 0.0 {
        (along / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [0, 1, 2].map(|a| from[a] + d[a] * s)
}

#[derive(Debug)]
pub(crate) struct WayIn {
    centre: [f64; 2],
    radius: f64,
    /// The farthest from the axis, and the nearest once it has come in from there.
    far: f64,
    near: Option<f64>,
    /// The first move of the coming helix.
    until: usize,
}

impl WayIn {
    /// The way to the helix `h`, from a piece of move `i`. When the cut before ended in this piece
    /// (`back`), the way starts where the piece is nearest to the axis.
    pub(crate) fn new(h: &Helix, i: usize, [from, to]: [[f64; 3]; 2], back: bool) -> WayIn {
        let from = if back {
            nearest(h.centre, [from, to])
        } else {
            from
        };
        let mut way = WayIn {
            centre: h.centre,
            radius: h.radius,
            far: 0.0,
            near: None,
            until: h.moves.start,
        };
        way.far = way.off(from);
        way.turns_back(i, to);
        way
    }

    fn off(&self, at: [f64; 3]) -> f64 {
        (at[0] - self.centre[0]).hypot(at[1] - self.centre[1])
    }

    /// The tool goes in towards the axis, nearer than the helix, and then out again: it was at a wall
    /// before, and goes to another one. Around a boss it never gets nearer than the helix.
    fn turns_back(&mut self, i: usize, to: [f64; 3]) -> bool {
        if i >= self.until {
            return false;
        }
        let d = self.off(to);
        match &mut self.near {
            Some(near) => {
                *near = near.min(d);
                d > *near + SAME_AXIS_MM
            }
            None => {
                self.far = self.far.max(d);
                if d < self.far.min(self.radius) - SAME_AXIS_MM {
                    self.near = Some(d);
                }
                false
            }
        }
    }
}

/// The first helix of a full turn that is not over yet. The moves come in order, so it only goes on.
#[derive(Debug, Default)]
pub(crate) struct Coming {
    next: usize,
    /// `next` was looked at, and makes a full turn.
    full: bool,
}

impl Coming {
    /// The helix of a full turn that `tool` cuts at or after move `i`, when it is the next one.
    pub(crate) fn helix<'a>(
        &mut self,
        prog: &'a Program,
        i: usize,
        tool: u32,
    ) -> Option<&'a Helix> {
        while let Some(h) = prog.helices.get(self.next) {
            if h.moves.end > i && (self.full || h.full()) {
                self.full = true;
                return Some(h).filter(|h| h.tool == Some(tool));
            }
            (self.next, self.full) = (self.next + 1, false);
        }
        None
    }
}

/// The place of an axis in cells of [`SAME_AXIS_MM`].
pub(crate) fn cell([x, y]: [f64; 2]) -> (i64, i64) {
    let at = |v: f64| (v / SAME_AXIS_MM).round() as i64;
    (at(x), at(y))
}

pub(crate) fn has_axis(axes: &BTreeSet<(u32, i64, i64)>, tool: u32, centre: [f64; 2]) -> bool {
    let (x, y) = cell(centre);
    (x - 1..=x + 1).any(|x| axes.range((tool, x, y - 1)..=(tool, x, y + 1)).count() > 0)
}
