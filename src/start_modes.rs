//! A program that moves before it gives G90 or G91, or that makes an arc or a cycle before G17, G18 or
//! G19 (#171): the run takes G90 and G17, and the control what is in force. Mazak and Okuma have
//! an error of their own (`mazak.rs`, `okuma_motion.rs`).
//! Provenance: ncfacts and manuals, in our own words. FANUC: parameter 3402 sets both at power-on
//! (B-64697EN/01 p.256). LinuxCNC: modes stay from the program or the MDI line before (p.928). The
//! facts of the others give a power-on state at most, and an MDI line can change that.

use nc_lint::token::Block;

use crate::catalog::tr;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::mazak::is_cycle;
use crate::words::{has_axis, has_centre};

const DISTANCE: &str = "start:distance";
const PLANE: &str = "start:plane";

impl Interp<'_> {
    /// Looks at a block whose modes are set and whose motion has not run. One warning for each mode.
    pub(crate) fn start_modes(&mut self, b: &Block, gs: &[i64]) {
        if self.d.control == Control::Mazak {
            return;
        }
        if gs.iter().any(|g| matches!(g, 900 | 910)) {
            self.said.insert(DISTANCE.into());
        }
        if gs.iter().any(|g| matches!(g, 170 | 180 | 190)) {
            self.said.insert(PLANE.into());
        }
        let motion = self.st.motion;
        let arc = matches!(motion, Some(20 | 30));
        // The axis words of these are no end point, or one in machine coordinates.
        let own = |g: &i64| matches!(g, 40 | 100 | 431 | 501 | 511 | 520 | 530 | 920);
        let home = gs.iter().any(|g| matches!(g, 280 | 300));
        let position = has_axis(b) && !gs.iter().any(own);
        let round = position && (arc || motion.is_some_and(is_cycle));
        let round = !home && (round || (arc && has_centre(b)));
        if position && !self.said.contains(DISTANCE) {
            self.said.insert(DISTANCE.into());
            let text = tr!("start_modes.distance", control = self.d.name);
            self.issue(b.line, Severity::Warning, "distance-unset", text);
        }
        if round && !self.said.contains(PLANE) {
            self.said.insert(PLANE.into());
            let text = tr!("start_modes.plane", control = self.d.name);
            self.issue(b.line, Severity::Warning, "plane-unset", text);
        }
    }
}
