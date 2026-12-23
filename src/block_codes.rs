//! What two codes of one block do to each other: G80 beside a motion code, the P of a work offset
//! beside an arc, a start code of a transform beside its cancel, and the one-shot tapping codes.
//! Provenance: our own code; the control facts are ncfacts claims, in our own words, with their
//! pages at each function.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use crate::cycles::CycleState;
use crate::dialect::{self, Control, Dialect};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak_words::whole;

/// G0 to G3.
pub(crate) fn is_path(g: i64) -> bool {
    matches!(g, 0 | 10 | 20 | 30)
}

/// Another motion code: a rigid tap, a probe or a canned cycle.
fn is_other_motion(g: i64) -> bool {
    matches!(g, 331 | 382..=385 | 730 | 740 | 760 | 810..=890)
}

fn is_motion(g: i64) -> bool {
    is_path(g) || is_other_motion(g)
}

/// G80 is not of the group of G0 to G3 (the pages are at [`after_g80`]).
fn g80_has_own_group(c: Control) -> bool {
    matches!(
        c,
        Control::Fanuc | Control::Haas | Control::Centroid | Control::Mazak
    )
}

/// The motion in force after a block with G80 (and no motion code after it). On FANUC, Haas,
/// Centroid and Mazak, G80 is of the group of the canned cycles and G0 to G3 of another one, so one
/// of these in the block stays, before or after the G80 (D74F-0210-PB11/02.1 p.124 and p.127; Haas
/// 96-8210 p.351 and p.353; Centroid CNC12 mill manual p.239 and p.240; for Mazak H740PB0041E p.33
/// gives group 09 to G80, the group of its cycles). With two motion codes no fact says so (#100).
/// With none in the block it is `back` ([`Interp::path_back`]). grblHAL goes back to G1 (p.13).
pub(crate) fn after_g80(c: Control, gs: &[i64], back: Option<i64>) -> Option<i64> {
    match c {
        Control::GrblHal => Some(10),
        _ if g80_has_own_group(c) => {
            let mut own = gs.iter().copied().filter(|&g| is_motion(g));
            match (own.next(), own.next()) {
                (None, _) => back,
                (one, None) => one.filter(|&g| is_path(g)),
                _ => None,
            }
        }
        // G80 is of a group of its own here too, but is to be alone in its block (Mach4 p.58).
        Control::Mach4 if !gs.iter().any(|&g| is_motion(g)) => back,
        _ => None,
    }
}

/// The last motion code of a block that the transform codes look at, G80 (800) included when it
/// leaves no motion in force, or a G0 or G1 of an earlier block.
pub(crate) fn own_motion(c: Control, gs: &[i64], back: Option<i64>) -> Option<i64> {
    let mut found = gs.iter().copied();
    let last = found.rfind(|&g| is_path(g) || g == 800 || crate::mazak::is_cycle(g))?;
    let kept = after_g80(c, gs, back).filter(|g| gs.contains(g) || matches!(g, 20 | 30));
    Some(kept.filter(|_| last == 800).unwrap_or(last))
}

/// The P of the block is the number of a work offset, not of the arc beside it: G54.1 (FANUC
/// D74F-0210-PB11/02.1 p.106, Mazak H740PB0041E p.316), Centroid's G54 (CNC12 mill manual p.253) and
/// Haas G154 (96-8210 p.441). No Haas fact names G54.1: gcode-sim reads it there as on FANUC (#112).
/// LinuxCNC has a P on an arc and no G54.1; PathPilot has both ([`turns_or_offset`]). With two P
/// words one is not explained. On Mach3 and Mach4 it is the number of G59 (Mach3 p.128) or G54.1 (Mach4 p.45), which
/// `mach_modes.rs` has checked. The P of a Centroid G64 is a preset (p.254), of no arc either.
///
/// `Err` when the number is not one of an offset: a whole number from 1 to 12 on Centroid (p.253), to
/// 99 on Haas (p.441), and to 300 on FANUC (p.106, the larger of its two options) and Mazak (p.316;
/// `mazak_words.rs` has read its P0 as P1 before).
pub(crate) fn offset_takes_p(d: &Dialect, b: &Block) -> Result<bool, String> {
    let smooth = d.control == Control::Centroid && b.has_code(('G', 640));
    if smooth && !b.has_code(('G', 541)) {
        return Ok(true);
    }
    let (codes, last): (&[i64], f64) = match d.control {
        Control::Mach3 | Control::Mach4 => (&[541, 590], f64::INFINITY),
        Control::Centroid => (&[541, 540], 12.0),
        Control::Haas => (&[541, 1540], 99.0),
        Control::Fanuc | Control::Mazak => (&[541], 300.0),
        _ => return Ok(false),
    };
    let Some(&g) = codes.iter().find(|&&g| b.has_code(('G', g))) else {
        return Ok(false);
    };
    let mut ps = b.words.iter().filter(|w| w.letter == 'P');
    let (Some(p), None) = (ps.next(), ps.next()) else {
        return Ok(false);
    };
    // The text is read too: P12.00000000000000001 is 12 as a floating-point number.
    let good = |v: f64| whole(&p.raw) && (1.0..=last).contains(&v);
    if last.is_infinite() || p.value.is_some_and(good) {
        return Ok(true);
    }
    Err(tr!(
        "block_codes.not_offset_number",
        code = fmt_code(g),
        last = last
    ))
}

/// PathPilot: a P that the G54.1 (P1 to P500, KB Programming 1100MX p.13) and the arc of a block may
/// both claim. No fact says which gets it. With P1 the path is one turn for both.
pub(crate) fn turns_or_offset(d: &Dialect, b: &Block, p: f64) -> bool {
    d.control == Control::Tormach && b.has_code(('G', 541)) && p != 1.0
}

/// Why the transform code `g` cannot start in its block (#117).
/// - Its cancel is there too. Haas allows one code of a group in a block (Workbook p.20), and the
///   two of each pair are one group (96-8210 p.352 and p.353; Centroid p.239). FANUC runs the last
///   one (D74F-0210-PB11/02.1 p.115), so there only the cancel before the start is clear; not for the
///   mirror, whose two codes both take the X and Y.
/// - G43 or G44 is there with a Z: that Z may be its move or the centre of the scaling.
pub(crate) fn start_fault(c: Control, b: &Block, g: i64, gs: &[i64]) -> Result<(), String> {
    let cancel = match g {
        160 => 150,
        510 => 500,
        511 => 501,
        680 => 690,
        _ => return Ok(()), // Haas G101 is alone in its block
    };
    let place = |code: i64| gs.iter().rposition(|&x| x == code);
    if let Some(off) = place(cancel) {
        let last_wins = c == Control::Fanuc && g != 511 && place(g) > Some(off);
        if !last_wins {
            return Err(tr!("block_codes.start_and_cancel", code = fmt_code(cancel)));
        }
    }
    if g == 510 && b.has('Z') && gs.iter().any(|x| matches!(x, 430 | 440)) {
        return Err(t("block_codes.z_of_g43_or_centre").into());
    }
    Ok(())
}

impl Interp<'_> {
    /// The G0 to G3 that a G80 with no motion code beside it leaves in force. With no cycle in force
    /// it cancels nothing, and G0 to G3 stay until another code of their group (Haas 96-8210 p.357,
    /// FANUC D74F-0210-PB11/02.1 p.104, Mach4 p.11; G80 is of group 09, Mach4 p.12 and
    /// [`after_g80`]). After a cycle only Centroid's facts name the motion: the one before the cycle
    /// (p.260). On LinuxCNC, PathPilot and Mach3, G80 ends every motion.
    pub(crate) fn path_back(&self) -> Option<i64> {
        match self.d.control {
            Control::Centroid => self.st.path,
            c if c == Control::Mach4 || g80_has_own_group(c) => {
                self.st.motion.filter(|&g| is_path(g))
            }
            _ => None,
        }
    }

    /// G0 to G3 end the cycle in force with no axis word too (Haas 96-8210 p.409, LinuxCNC p.965), so
    /// the next cycle keeps nothing of it. A move in them does so already, on every control. A cycle
    /// code in the same block is a new cycle, which needs its own Z and R. Not on Mazak, where such a
    /// block is an error already.
    pub(crate) fn path_code(&mut self, g: i64, gs: &[i64]) {
        (self.st.motion, self.st.path) = (Some(g), Some(g));
        if self.d.control != Control::Mazak || !gs.iter().copied().any(is_other_motion) {
            self.st.cycle = CycleState::default();
        }
    }

    /// G80 and motion codes in one block that the control refuses, or that no fact puts in order,
    /// whatever their order: an error, and true. The block is not run, and no motion is in force.
    /// - LinuxCNC (p.920) and PathPilot (KB 1100MX p.4): one code of a modal group in a block, and G80
    ///   is of the group of all motion codes.
    /// - Haas: the same rule (96-8210 p.461), and G80 is of the group of the cycles (p.353). No Mazak
    ///   fact says which of two codes of that group counts.
    /// - FANUC (D74F-0210-PB11/02.1 p.115) and Centroid (CNC12 mill manual p.240) run the last code of
    ///   a group, so `G80 G81` is the cycle there. Two motion codes beside G80 are an error, as at
    ///   [`after_g80`].
    ///
    /// Mach3 and Mach4 get a warning when the motion code is after the G80 (Mach4 p.58: G80 on its own
    /// line); before it, the G80 leaves no motion ([`Interp::no_motion`]). Grbl and grblHAL have their
    /// own check of the groups.
    pub(crate) fn g80_clash(&mut self, b: &Block, gs: &[i64]) -> bool {
        // G33.1 has its own error (`rigid_tap_clash`).
        if !gs.contains(&800) || gs.contains(&331) {
            return false;
        }
        let own: Vec<i64> = gs.iter().copied().filter(|&g| is_motion(g)).collect();
        self.st.said.ended = own.first().copied();
        let Some(&first) = own.first() else {
            return false;
        };
        let (c, one) = (self.d.control, fmt_code(first));
        let why = match c {
            Control::LinuxCnc | Control::Tormach => {
                tr!("block_codes.one_motion_code", code = one)
            }
            _ if g80_has_own_group(c) && own.len() > 1 => {
                let codes: Vec<String> = own.iter().map(|&g| format!("G{}", fmt_code(g))).collect();
                let codes = codes.join(t("block_codes.and"));
                tr!("block_codes.two_motion_codes", codes = codes)
            }
            Control::Haas | Control::Mazak if is_other_motion(first) => {
                tr!("block_codes.one_modal_group", code = one)
            }
            Control::Mach3 | Control::Mach4 => {
                // No motion is left when the G80 is the last of them.
                if self.st.motion.is_some() {
                    let text = t("block_codes.g80_not_alone");
                    self.once(b.line, Severity::Warning, "g80-not-alone", text.into());
                }
                return false;
            }
            _ => return false,
        };
        self.issue(b.line, Severity::Error, "no-motion-mode", why);
        (self.st.motion, self.st.path) = (None, None);
        self.st.cycle = CycleState::default();
        self.unknown_axes(b);
        true
    }

    /// The checks that leave the motion of a block out, each an error, in an order in which one block
    /// gets one of them: `clash80` ([`Self::g80_clash`]) and a one-shot tap, whose R is its own, come
    /// before those of the cycle in force. The second value: the cycle is run at the XY where the tool
    /// is ([`Self::cycle_without_axes`]).
    pub(crate) fn motion_stopped(
        &mut self,
        b: &Block,
        gs: &[i64],
        home: Option<i64>,
        clash80: bool,
    ) -> (bool, bool) {
        if clash80 || self.one_shot_tap(gs) || self.cycle_cancelled(b, gs, home) {
            return (true, false);
        }
        let here = self.cycle_without_axes(b, gs);
        let stopped = self.rigid_tap_clash(b, gs) || self.cycle_beside(b, gs, home);
        (stopped, here)
    }

    /// P13 beside G54 on Centroid, or P301 beside G54.1 on FANUC: no such work offset, so where the
    /// moves after it go is not known. A G54.1 with no P is read as before. A P that a dwell or a G30
    /// can take too has its own error (`block_words.rs`).
    pub(crate) fn check_offset_number(&mut self, b: &Block) {
        if b.has('P')
            && !self.seen.shared_p
            && let Err(text) = offset_takes_p(self.d, b)
        {
            self.issue(b.line, Severity::Error, "work-offset", text);
        }
    }

    /// Axis words that no motion takes. A G80 after the motion code of this block, or of the last
    /// block with a G80, is named, where the facts do not say that the motion stays (Mach4 p.58: G80
    /// on its own line; a cycle code before the G80 on FANUC and Centroid).
    pub(crate) fn no_motion(&mut self, b: &Block, gs: &[i64]) {
        let own = gs.iter().copied().find(|&g| is_motion(g));
        let before = self.st.said.ended;
        let why = match own.filter(|_| gs.contains(&800)).or(before) {
            Some(g) => tr!("block_codes.g80_left_no_motion", code = fmt_code(g)),
            None => t("block_codes.axis_words_no_motion").into(),
        };
        self.issue(b.line, Severity::Error, "no-motion-mode", why);
    }

    /// True for a block with a one-shot tapping code (Haas G174, G184: [`dialect::one_block_tapping`]),
    /// which is an error already (#61). X, Y and Z are the bottom of its hole (96-8210 p.447), so they
    /// are no move of the G0 or the cycle in force, and where the tool is after it is not known. A code
    /// of group 00 holds for its own block and the other groups stay (Workbook p.20), so the blocks
    /// after it run in the motion before it, from that unknown place.
    pub(crate) fn one_shot_tap(&mut self, gs: &[i64]) -> bool {
        let codes = dialect::one_block_tapping(self.d.control);
        let found = gs.iter().any(|g| codes.contains(g));
        if found {
            (0..3).for_each(|axis| self.forget(axis));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g80_leaves_the_motion_of_its_block_only_where_the_groups_differ() {
        for c in [
            Control::Fanuc,
            Control::Haas,
            Control::Centroid,
            Control::Mazak,
        ] {
            assert_eq!(after_g80(c, &[0, 800], None), Some(0));
            assert_eq!(after_g80(c, &[800, 10], None), Some(10));
            for gs in [&[800][..], &[0, 10, 800], &[0, 810, 800], &[810, 800]] {
                assert_eq!(after_g80(c, gs, None), None, "{gs:?}");
            }
            assert_eq!(own_motion(c, &[20, 800], None), Some(20));
            assert_eq!(own_motion(c, &[810, 800], None), Some(800));
            assert_eq!(own_motion(c, &[800, 810], None), Some(810));
        }
        for c in [Control::LinuxCnc, Control::Tormach, Control::Mach4] {
            assert_eq!(after_g80(c, &[0, 800], None), None);
        }
        // The motion before it comes back only with no other code.
        let back = |c, gs: &[i64]| after_g80(c, gs, Some(10));
        assert_eq!(back(Control::Centroid, &[800]), Some(10));
        assert_eq!(own_motion(Control::Centroid, &[800], Some(20)), Some(20));
        assert_eq!(back(Control::Centroid, &[0, 800]), Some(0));
        assert_eq!(back(Control::Centroid, &[0, 810, 800]), None);
        assert_eq!(back(Control::Fanuc, &[800]), Some(10));
        assert_eq!(back(Control::Mach4, &[800]), Some(10));
        assert_eq!(back(Control::Mach4, &[0, 800]), None);
        assert_eq!(back(Control::LinuxCnc, &[800]), None);
        // A G0 or G1 of an earlier block is not the block's own motion code.
        assert_eq!(own_motion(Control::Fanuc, &[800], Some(10)), Some(800));
        assert_eq!(after_g80(Control::GrblHal, &[800], None), Some(10));
    }
}
