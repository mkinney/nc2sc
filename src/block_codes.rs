//! What two codes of one block do to each other: G80 beside a motion code, the P of a work offset
//! beside an arc, a start code of a transform beside its cancel, and the one-shot tapping codes.
//! Provenance: our own code; the control facts are ncfacts claims, in our own words, with their
//! pages at each function.

use nc_lint::token::Block;

use crate::dialect::{self, Control, Dialect};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;

/// G0 to G3.
fn is_path(g: i64) -> bool {
    matches!(g, 0 | 10 | 20 | 30)
}

/// Another motion code: a rigid tap, a probe or a canned cycle.
fn is_other_motion(g: i64) -> bool {
    matches!(g, 331 | 382..=385 | 730 | 740 | 760 | 810..=890)
}

/// The motion in force after a block with G80 (and no motion code after it). On FANUC, Haas,
/// Centroid and Mazak, G80 is of the group of the canned cycles and G0 to G3 of another one, so one
/// of these in the block stays, before or after the G80 (D74F-0210-PB11/02.1 p.124 and p.127; Haas
/// 96-8210 p.351 and p.353; Centroid CNC12 mill manual p.239 and p.240; for Mazak H740PB0041E p.33
/// gives group 09 to G80, the group of its cycles). With two motion codes no fact says so (#100).
/// grblHAL goes back to G1 (p.13).
pub(crate) fn after_g80(c: Control, gs: &[i64]) -> Option<i64> {
    match c {
        Control::GrblHal => Some(10),
        Control::Fanuc | Control::Haas | Control::Centroid | Control::Mazak => {
            let mut path = gs.iter().copied().filter(|&g| is_path(g));
            let one = path.next().filter(|_| path.next().is_none());
            one.filter(|_| !gs.iter().any(|&g| is_other_motion(g)))
        }
        _ => None,
    }
}

/// The last motion code of a block that the transform codes look at, G80 (800) included when it
/// leaves no motion in force.
pub(crate) fn own_motion(c: Control, gs: &[i64]) -> Option<i64> {
    let mut found = gs.iter().copied();
    let last = found.rfind(|&g| is_path(g) || g == 800 || crate::mazak::is_cycle(g))?;
    let kept = after_g80(c, gs).filter(|_| last == 800);
    Some(kept.unwrap_or(last))
}

/// The P of the block is the number of a work offset, not of the arc beside it: G54.1 (FANUC
/// D74F-0210-PB11/02.1 p.106, Mazak H740PB0041E p.316) and Centroid's G54 (CNC12 mill manual p.253).
/// LinuxCNC and PathPilot have a P on an arc and no G54.1. With two P words one is not explained.
pub(crate) fn offset_takes_p(d: &Dialect, b: &Block) -> bool {
    let offset = match d.control {
        Control::Centroid => b.has_code(('G', 541)) || b.has_code(('G', 540)),
        Control::Fanuc | Control::Haas | Control::Mazak => b.has_code(('G', 541)),
        _ => false,
    };
    offset && b.words.iter().filter(|w| w.letter == 'P').count() == 1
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
            return Err(format!(
                "with G{}, which ends it, in one block: write one of them",
                fmt_code(cancel)
            ));
        }
    }
    if g == 510 && b.has('Z') && gs.iter().any(|x| matches!(x, 430 | 440)) {
        return Err(
            "with G43 or G44 and a Z in its block: the Z may be a move or the centre of the scaling"
                .into(),
        );
    }
    Ok(())
}

impl Interp<'_> {
    /// Axis words that no motion takes. A G80 after the motion code of the block is named, where the
    /// facts do not say that the motion stays (LinuxCNC p.920 and PathPilot KB 1100MX p.4: one code
    /// of a modal group in a block; Mach4 p.58: G80 on its own line).
    pub(crate) fn no_motion(&mut self, b: &Block, gs: &[i64]) {
        let own = gs.iter().find(|&&g| is_path(g) || is_other_motion(g));
        let why = match own.filter(|_| gs.contains(&800)) {
            Some(&g) => format!(
                "G{} and G80 in one block leave no motion mode in force on this control: the move is not simulated; write G80 in a block of its own before it",
                fmt_code(g)
            ),
            None => {
                "axis words with no motion mode in force: the move is not simulated".to_string()
            }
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
            assert_eq!(after_g80(c, &[0, 800]), Some(0));
            assert_eq!(after_g80(c, &[800, 10]), Some(10));
            for gs in [&[800][..], &[0, 10, 800], &[0, 810, 800], &[810, 800]] {
                assert_eq!(after_g80(c, gs), None, "{gs:?}");
            }
            assert_eq!(own_motion(c, &[20, 800]), Some(20));
            assert_eq!(own_motion(c, &[810, 800]), Some(800));
            assert_eq!(own_motion(c, &[800, 810]), Some(810));
        }
        for c in [Control::LinuxCnc, Control::Tormach, Control::Mach4] {
            assert_eq!(after_g80(c, &[0, 800]), None);
        }
        assert_eq!(after_g80(Control::GrblHal, &[800]), Some(10));
    }
}
