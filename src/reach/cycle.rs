//! The levels of a canned cycle for the travel check (#18): the Z it starts from, R and the return
//! level can be of different work offsets and tools. Provenance: our own checks; the return levels
//! are those of `cycles.rs`.

use super::{Frame, NOISE_MM, Reach};

/// The Z before the first hole of a cycle, with the work offset and the tool it was written in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Initial {
    z: f64,
    offset: usize,
    tool: u32,
    /// It is itself a return level that is not known ([`super::Frame::doubt`]).
    doubt: bool,
}

impl Reach {
    /// The current number of this axis was written in another work offset than the one in force. It
    /// is known with or without a travel to check.
    pub(crate) fn in_other_offset(&self, axis: usize) -> bool {
        self.at.offset[axis] != self.now
    }

    /// A cycle starts from this Z.
    pub(crate) fn cycle_starts(&mut self, z: Option<f64>) {
        self.initial = z.map(|z| Initial {
            z: z + self.at.delta[2],
            offset: self.at.offset[2],
            tool: self.at.tool,
            doubt: self.at.doubt.is_some(),
        });
    }

    /// An incremental cycle counts its levels from `z`, the Z it started from.
    pub(crate) fn count_from_initial(&mut self, z: f64) {
        if let Some(i) = self.initial {
            let doubt = self.at.doubt.or(i.doubt.then_some(i.z));
            self.level(i.z - z, i.offset, i.tool);
            self.at.doubt = doubt;
        }
    }

    /// An incremental cycle counts its levels from where the tool was at the start of the block.
    pub(crate) fn count_from(&mut self, start: &Frame) {
        self.level(start.delta[2], start.offset[2], start.tool);
        self.at.doubt = start.doubt;
    }

    fn level(&mut self, delta: f64, offset: usize, tool: u32) {
        (self.at.delta[2], self.at.offset[2], self.at.tool) = (delta, offset, tool);
    }

    /// G98: a cycle whose R is not counted from the first Z goes from R back to `back`: the Z it
    /// started from, or with `higher` the higher of that and R. The two can be of different work offsets and tools; when the
    /// machine position of one of them is then not given, which is higher is not known.
    pub(crate) fn returns(&mut self, r: f64, back: f64, higher: bool) {
        let Some(i) = self.initial else {
            return;
        };
        // R was written just now, or counted from where the tool was.
        let (now, new) = (self.at.offset[2], self.at.tool);
        let r = r + self.at.delta[2];
        let zero = |o: usize, t: u32| self.travel.as_ref()?.level(&self.names[o], t);
        let mut doubt = i.doubt;
        let to_r = higher
            && match (zero(i.offset, i.tool), zero(now, new)) {
                (Some(a), Some(b)) => i.z + a < r + b,
                _ => {
                    doubt |= (i.offset, i.tool) != (now, new);
                    i.z < r
                }
            };
        if to_r {
            self.level(r - back, now, new);
        } else {
            self.level(i.z - back, i.offset, i.tool);
        }
        self.at.doubt = doubt.then_some(if to_r { r } else { i.z });
    }

    /// Z goes to `z`. From a level that is not known, any other Z is not known either; the level
    /// itself needs no check, because the tool was at both of the two before.
    pub(super) fn check_doubt(&mut self, line: usize, z: f64) {
        if self.at.doubt.is_some_and(|at| (z - at).abs() > NOISE_MM) {
            self.unsure.get_or_insert(line);
        }
    }
}
