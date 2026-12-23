//! The repeat count of a canned cycle (#110): which word it is on each control, which counts are
//! refused, and what a count of zero does.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::{Interp, MoveKind, fmt_code};
use crate::issue::Severity;
use crate::mazak_words::whole;

impl Interp<'_> {
    /// How often the cycle `m` drills in this block, or why that is not known. The count is K on
    /// FANUC (0i-F Plus MC manual p.48) and Centroid (CNC12 mill manual p.259), and L on the others
    /// (LinuxCNC p.966, PathPilot 24R manual p.183, Haas NGC p.412, Mazak MATRIX EIA/ISO p.202, Mach3
    /// p.130, Mach4 p.59); Haas K on G83 is a peck depth.
    pub(crate) fn repeats(&mut self, b: &Block, m: i64) -> Result<usize, String> {
        let control = self.d.control;
        let cycle = format!("G{}", fmt_code(m));
        let family = self.d.linuxcnc_family();
        // On Haas M66 is a relay with no L (96-8210 p.480); no FANUC fact names M66.
        // M66 has an L (wait mode) and a Q (time) of its own: LinuxCNC p.982, PathPilot KB 1100MX p.21.
        let peck = matches!(m, 730 | 830) && b.has('Q');
        if (family || control == Control::Fanuc) && b.has_code(('M', 660)) && (b.has('L') || peck) {
            return Err(format!(
                "M66 with L or Q in a block of {cycle}: they can be those of M66 or of the cycle"
            ));
        }
        let letter = match control {
            // The L of G83 is a dwell (p.267).
            Control::Centroid if b.has('L') && m != 830 => {
                return Err(format!(
                    "L in a block of {cycle}: centroid repeats a cycle with K (p.259), and no fact gives a meaning to this L"
                ));
            }
            Control::Centroid => 'K',
            // L is the word of the Series 15 program format (0i-F Plus MC manual p.207).
            Control::Fanuc if !b.has('K') && b.has('L') => {
                let text = "L taken as the repeat count of a cycle: fanuc counts with K, and with L only in the Series 15 program format (p.207)";
                self.once(b.line, Severity::Warning, "cycle", text.into());
                'L'
            }
            Control::Fanuc => 'K',
            _ => 'L',
        };
        let Some(word) = b.word(letter) else {
            return Ok(1);
        };
        // LinuxCNC p.963 and PathPilot KB 1100MX p.16: a positive whole number. FANUC p.40 and Haas
        // (Workbook p.32) take 0. No Centroid fact gives a meaning to K0.
        let from = if family || control == Control::Centroid {
            1.0
        } else {
            0.0
        };
        match word.value {
            Some(n) if whole(&word.raw) && n >= from => Ok(n as usize),
            _ => Err(format!(
                "the repeat count {letter} of {cycle} is not a whole number from {from} up"
            )),
        }
    }

    /// A count of zero drills nothing. Haas goes to the X and Y of the block (96-8210 p.465); for the
    /// other controls no fact says if the tool moves there, so these axes are not known afterwards.
    pub(crate) fn no_hole(&mut self, b: &Block, scale: f64) {
        if self.d.control != Control::Haas {
            for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
                if b.has(l) {
                    self.forget(axis);
                }
            }
            return;
        }
        let mut to = self.st.pos;
        for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
            let Some(v) = b.word(l).and_then(|w| w.value) else {
                continue;
            };
            if self.st.absolute {
                self.reach.written(axis, self.st.tool);
                to[axis] = Some(v * scale);
            } else {
                to[axis] = to[axis].map(|p| p + v * scale);
            }
        }
        if b.has('X') || b.has('Y') {
            self.emit(b.line, MoveKind::Rapid, to, true);
        }
    }
}
