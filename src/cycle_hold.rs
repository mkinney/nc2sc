//! X and Y in a cycle block with a repeat count of 0 (K0, L0), which stores the cycle and drills
//! nothing (#117). The fact (FANUC D74F-0210-PB11/02.1 p.180) does not say if the control keeps the
//! X or Y of that block for the next hole. Provenance: that ncfacts claim and our own code.

use nc_lint::token::Block;

use crate::interp::Interp;
use crate::issue::Severity;
use crate::transform::Kind;

const AXES: [char; 2] = ['X', 'Y'];

impl Interp<'_> {
    /// Notes the X and Y of a block that drills nothing, when they are not where the next hole is
    /// taken to be without them. `before` is the transform before the block: polar coordinates keep
    /// a radius and an angle in it.
    pub(crate) fn hold_xy(&mut self, b: &Block, scale: f64, before: Kind) {
        for (i, l) in AXES.into_iter().enumerate() {
            let Some(v) = b.word(l).and_then(|w| w.value) else {
                continue;
            };
            let same = |old: Option<f64>, new: f64| old.is_some_and(|o| (o - new).abs() < 1e-9);
            let stays = match before {
                Kind::Polar { radius, .. } if i == 0 => same(radius, v * scale),
                Kind::Polar { angle, .. } => same(angle, v),
                _ if self.st.absolute => same(self.st.pos[i], v * scale),
                _ => v == 0.0,
            };
            self.st.cycle.held[i] = !stays;
        }
    }

    /// True: the hole leaves out an X or Y that only a block with a repeat count of 0 gave. An error,
    /// and the hole is not drilled.
    pub(crate) fn held_xy_fault(&mut self, b: &Block) -> bool {
        let held = std::mem::take(&mut self.st.cycle.held);
        let lost = (AXES.into_iter().zip(held)).find(|&(l, held)| held && !b.has(l));
        let Some((l, _)) = lost else {
            return false;
        };
        let text = format!(
            "this hole has no {l}, and the {l} before it is in a block with a repeat count of 0: no fact says if the control keeps it; give {l} in this block"
        );
        self.issue(b.line, Severity::Error, "cycle", text);
        (0..2).for_each(|axis| self.forget(axis));
        true
    }
}
