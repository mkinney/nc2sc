//! The work offsets that each control has (#101): a code that its facts do not name, or a P out of
//! its range, is an error. Mach3 and Mach4 have their own check (`mach_modes.rs`), as have the
//! Grbl family (`grbl.rs`, `grblhal.rs`) and Mazak (`mazak_words.rs`).
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak_words::whole;

/// FANUC G54.1 has 48 or 300 sets, by the option that is installed (D74F-0210-PB11/02.1 p.106).
const FANUC_SETS: [f64; 2] = [48.0, 300.0];

impl Interp<'_> {
    /// Checks a work offset (G54 to G59.9, times ten). `own_p`: a P in the block of a G54 is its own,
    /// not that of a dwell, a cycle or a call.
    pub(crate) fn check_offset(&mut self, b: &Block, g: i64, own_p: bool) {
        let control = self.d.control;
        let high = match (control, g) {
            (Control::Mach3 | Control::Mach4 | Control::Mazak, _) => return,
            (Control::Grbl | Control::GrblHal, _) => return,
            (Control::Fanuc, 540) if own_p && b.has('P') => {
                let text = "G54 with a P: no fact says what it selects on fanuc (G54.1 P is the additional work offset); gcode-sim took it as an offset of its own";
                self.once(b.line, Severity::Warning, "work-offset", text.into());
                return;
            }
            // WCS 7 to 18 (CNC12 mill manual p.253).
            (Control::Centroid, 540) if own_p && b.has('P') => 12.0,
            (_, g) if g % 10 == 0 => return,
            // LinuxCNC p.954, PathPilot KB 1100MX p.13.
            (Control::LinuxCnc | Control::Tormach, 591..=593) => return,
            // PathPilot KB 1100MX p.13.
            (Control::Tormach, 541) => 500.0,
            (Control::Fanuc, 541) => FANUC_SETS[1],
            _ => {
                let text = format!(
                    "G{} is not a work offset in the facts of {}",
                    fmt_code(g),
                    self.d.name
                );
                self.issue(b.line, Severity::Error, "work-offset", text);
                return;
            }
        };
        let p = b.word('P').filter(|w| whole(&w.raw)).and_then(|w| w.value);
        let Some(p) = p.filter(|p| (1.0..=high).contains(p)) else {
            let text = format!(
                "G{} needs a whole P from 1 to {high} on {}",
                fmt_code(g),
                self.d.name
            );
            self.issue(b.line, Severity::Error, "work-offset", text);
            return;
        };
        if control == Control::Fanuc && p > FANUC_SETS[0] {
            let text = "G54.1 with a P over 48: only a control with the option of 300 work offsets has it (D74F-0210 p.106)";
            self.once(b.line, Severity::Warning, "work-offset", text.into());
        }
    }
}
