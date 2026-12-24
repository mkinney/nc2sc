//! What an arc needs from the work offsets, with or without a travel (#141). Provenance: our own
//! check.

use super::Reach;

impl Reach {
    /// The current number of this axis was written in another work offset than the one in force.
    pub(crate) fn arc_from_other_offset(&self, axis: usize) -> bool {
        self.at.offset[axis] != self.now
    }
}
