//! An arc whose start and end radii differ, on the controls with no limit of their own in
//! `dialect.rs` (#172): FANUC, Haas and Centroid.
//! Provenance: FANUC parameter 3410 sets the difference that is allowed, and more is alarm PS0020
//! (D74F-0210 p.110). No page of Haas or Centroid that gives a number could be opened. The two steps
//! are the limits of LinuxCNC (p.934), as for the other controls with no number.

use crate::catalog::{f4, tr};
use crate::dialect::{Control, LCNC_RADIUS};
use crate::interp::Interp;
use crate::issue::{Severity, Units};

impl Interp<'_> {
    /// Above 0.5 mm the two ends do not belong to one arc: an error. Under that, and above both
    /// 0.005 mm and 0.1 % of the radius, a warning.
    pub(crate) fn arc_doubt(&mut self, line: usize, r0: f64, r1: f64) {
        if self.d.arc_radius_rule.is_some()
            || !LCNC_RADIUS.refuses(r0, r1, self.st.units == Some(Units::Inch))
        {
            return;
        }
        let by = (r0 - r1).abs();
        let severity = if by > LCNC_RADIUS.max_mm {
            Severity::Error
        } else {
            Severity::Warning
        };
        let text = if self.d.control == Control::Fanuc {
            tr!("arc_doubt.fanuc", by = f4(by))
        } else {
            tr!("arc_doubt.not_known", by = f4(by), control = self.d.name)
        };
        self.issue(line, severity, "arc-radius", text);
    }
}
