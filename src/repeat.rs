//! The repeat count of a canned cycle (#110): which word it is on each control, which counts are
//! refused, and what a count of zero does.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind, fmt_code};
use crate::issue::Severity;
use crate::mazak_words::whole;
use crate::transform::{Kind, Transform};

/// Two positions closer than this (mm) are one: float noise of G91 and of polar coordinates.
const SAME_MM: f64 = 1e-6;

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
            return Err(tr!("repeat.m66_with_l_q", cycle = cycle));
        }
        let letter = match control {
            // The L of G83 is a dwell (p.267).
            Control::Centroid if b.has('L') && m != 830 => {
                return Err(tr!("repeat.l_on_centroid", cycle = cycle));
            }
            Control::Centroid => 'K',
            // L is the word of the Series 15 program format (0i-F Plus MC manual p.207).
            Control::Fanuc if !b.has('K') && b.has('L') => {
                let text = t("repeat.l_on_fanuc");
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
            _ => Err(tr!(
                "repeat.count_not_whole",
                letter = letter,
                cycle = cycle,
                from = from
            )),
        }
    }

    /// A count of zero drills nothing. Haas goes to the X and Y of the block (96-8210 p.465); for the
    /// other controls no fact says if the tool moves there. An axis where it makes no difference stays
    /// known. The others are not known afterwards, and a move that needs them is reported
    /// (`sim.rs`). `given` is the transform with the polar radius and angle of this block.
    pub(crate) fn no_hole(
        &mut self,
        b: &Block,
        scale: f64,
        polar: Option<[f64; 2]>,
        given: Transform,
    ) {
        let mut to = self.st.pos;
        for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
            if let Some(p) = polar {
                to[axis] = Some(p[axis]);
            } else if let Some(v) = b.word(l).and_then(|w| w.value) {
                to[axis] = if self.st.absolute {
                    Some(v * scale)
                } else {
                    to[axis].map(|p| p + v * scale)
                };
            }
        }
        if self.d.control == Control::Haas {
            for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
                if self.st.absolute && b.has(l) {
                    self.reach.written(axis, self.st.tool);
                }
            }
            if b.has('X') || b.has('Y') {
                self.emit(b.line, MoveKind::Rapid, to, true);
            }
            return;
        }
        forget_polar(&mut self.st.transform.kind, &given.kind);
        self.maybe_there(b, to, polar.is_some());
        let from = self.st.pos;
        let same = |axis: usize| match (from[axis], to[axis]) {
            (Some(p), Some(q)) => (p - q).abs() < SAME_MM,
            (None, None) => true,
            _ => false,
        };
        let moved: Vec<usize> = (0..2).filter(|axis| !same(*axis)).collect();
        if moved.is_empty() {
            return;
        }
        // If the tool does go there, it goes at this Z.
        if let Some(z) = self.st.transform.apply(from)[2] {
            self.out.blind_z.push((b.line, z));
        }
        moved.into_iter().for_each(|axis| self.forget(axis));
        self.after_zero = true;
    }

    /// The travel check (#18) sees the X and Y of a block with a count of zero, as the tool may go
    /// there. Where the check stands does not change: the tool may be where it was, too.
    fn maybe_there(&mut self, b: &Block, to: [Option<f64>; 3], polar: bool) {
        if !self.reach.is_on() || !(b.has('X') || b.has('Y')) {
            return;
        }
        let mark = self.reach.mark();
        for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
            if polar || (self.st.absolute && b.has(l)) {
                self.reach.written(axis, self.st.tool);
            }
        }
        let [x, y, _] = self.st.transform.apply(to);
        self.reach.see(b.line, [x, y, None]);
        self.reach.back_to(mark);
        let text = t("repeat.zero_in_travel_check");
        self.once(b.line, Severity::Note, "cycle", text.into());
    }
}

/// No fact says if the polar radius and angle of a block with a count of zero are kept: one that this
/// block changes is not known afterwards, and a later move that needs it is an error.
fn forget_polar(now: &mut Kind, given: &Kind) {
    if let (
        Kind::Polar { radius, angle },
        Kind::Polar {
            radius: r,
            angle: a,
        },
    ) = (now, given)
    {
        *radius = radius.filter(|v| Some(*v) == *r);
        *angle = angle.filter(|v| Some(*v) == *a);
    }
}
