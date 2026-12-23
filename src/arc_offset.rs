//! An arc that starts at a number of one work offset and takes its end or its centre from another
//! (#141): its shape depends on the distance between the two, which the program does not give.
//! Provenance: plane geometry, our own check.

use crate::catalog::tr;
use nc_lint::token::Block;

use crate::interp::Interp;
use crate::issue::Severity;
use crate::transform::Kind;

impl Interp<'_> {
    /// An arc cannot start at a number of one work offset and take its end or its centre from
    /// another. With a travel to check that holds for the tool of Z too (#18).
    pub(crate) fn check_arc_start(&mut self, b: &Block) -> Result<(), String> {
        let mut from = [false; 3];
        for (axis, (l, centre)) in [('X', 'I'), ('Y', 'J'), ('Z', 'K')].into_iter().enumerate() {
            let named = (self.st.absolute && b.has(l)) || (self.st.arc_absolute && b.has(centre));
            let known = self.st.pos[axis].is_some();
            if named && known && self.reach.of_another(axis, self.st.tool) {
                return Err(tr!("words.arc_starts_another_work", axis = l));
            }
            from[axis] = named;
        }
        self.check_arc_offset(b.line, from)
    }

    /// An error for an axis of the arc's plane; a warning for the axis across it, where only the
    /// slope of the helix is not known. `named`: the axes for which the block has a number of the
    /// work offset in force. An axis with none stays where the machine is, and an incremental
    /// number counts from there. Before the words are read: that takes the end as written.
    pub(crate) fn check_arc_offset(&mut self, line: usize, named: [bool; 3]) -> Result<(), String> {
        let across = match self.st.plane {
            17 => 2,
            18 => 1,
            _ => 0,
        };
        // Polar coordinates make both X and Y from a radius and an angle, also when one is named.
        let polar = matches!(self.st.transform.kind, Kind::Polar { .. });
        let xy = polar && (named[0] || named[1]);
        let mut slope = false;
        for (axis, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let given = named[axis] || (xy && axis < 2);
            if !given || self.st.pos[axis].is_none() || !self.reach.arc_from_other_offset(axis) {
                continue;
            }
            if axis != across {
                return Err(tr!("arc_offset.shape_not_known", axis = l));
            }
            slope = true;
        }
        if slope {
            let text = tr!("arc_offset.slope_not_known", axis = ['X', 'Y', 'Z'][across]);
            self.issue(line, Severity::Warning, "arc-work-offset", text);
        }
        Ok(())
    }
}
