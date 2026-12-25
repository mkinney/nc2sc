//! A canned cycle that starts below its R level (#166): whether the control goes up to R before it
//! moves in X and Y.
//! Provenance: LinuxCNC p.963, PathPilot (KB 1100MX p.16), NIST RS274NGC v3 p.31 and Mach3Mill
//! section 10.7.24.1 go up to R first. FANUC moves X and Y, then goes to R at rapid (B-64694EN-2/01
//! p.38), and so does Haas (96-8210 p.462, Workbook p.81; for a start below R: #166). The facts of
//! the others do not say it.

use crate::catalog::t;
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::issue::Severity;

impl Interp<'_> {
    /// The cycle starts below R, and its hole is at `xy`. True: the tool goes up to R first. Where
    /// that is not known, the lower path is run, X and Y at the present height: it meets all that
    /// the higher one can.
    pub(crate) fn lifts_first(&mut self, line: usize, xy: [f64; 2]) -> bool {
        match self.d.control {
            Control::LinuxCnc | Control::Tormach | Control::Mach3 => true,
            Control::Fanuc | Control::Haas => false,
            Control::Mazak => {
                let text = t("cycle_start.not_known");
                self.once(line, Severity::Error, "cycle", text.into());
                true
            }
            _ => {
                // Straight up over the hole there is only one way.
                if self.st.pos[0] != Some(xy[0]) || self.st.pos[1] != Some(xy[1]) {
                    let text = t("cycle_start.lower_path");
                    self.once(line, Severity::Warning, "cycle", text.into());
                }
                false
            }
        }
    }

    /// The rapid straight up to R.
    pub(crate) fn lift(&mut self, line: usize, r: f64) {
        let up = [self.st.pos[0], self.st.pos[1], Some(r)];
        self.emit(line, MoveKind::Rapid, up, true);
    }
}
