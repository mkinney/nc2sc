//! The rules of cutter compensation that read the words of a block: the radius that D names, the
//! axis move that FANUC needs, the I, J and K that are not followed, the codes that a control does
//! not take while compensation is on, and the lengths of the lead-in and the lead-out.
//! Provenance: what the controls do, from ncfacts in our own words (the manual page is beside each
//! rule; the manuals are named in `dialect.rs`). Our own code (#1).

use crate::catalog::{f4, t, tr};
use nc_lint::token::Block;

use crate::comp::Path;
use crate::dialect::Control;
use crate::interp::{Interp, MoveKind};
use crate::motion::{MAX_COORD_MM, in_range};
use crate::reach::Frame;
use crate::threads::Rates;
use crate::transform::Kind;
use crate::transform_codes::takes_axes;
use crate::words::{has_axis, has_centre};

/// FANUC p.128: the blocks of G41, G42 and G40 each need an axis move.
pub(crate) const NO_MOVE: &str = "comp_words.fanuc_needs_move_block";
/// FANUC p.176: with I, J or K the control ends the last move at another point.
pub(crate) const VECTOR: &str = "comp_words.g40_move_after_not";

/// Two positions with different zeros do not give the direction of a move, so not its offset (#18).
const CROSSES: &str = "comp_words.travel_check_move_after";

/// LinuxCNC p.920, PathPilot (KB Post Processor Guidelines p.1), Haas p.20 and Centroid p.240: one
/// G word of a modal group per block, and G40, G41 and G42 are one group. FANUC runs the last of
/// them (FANUC America training p.115), so the path depends on the control: an error here.
pub(crate) const GROUP: &str = "comp_words.g40_g41_g42_more";

pub(crate) fn short(r: f64) -> String {
    tr!("comp_words.move_too_short_compensation", radius = f4(r))
}

/// The spindle state, the rates (for the pitch of a thread, #16), the tool and the work offsets
/// (for the travel, #18) of a move's own block: it is cut after later blocks are read.
#[derive(Debug, Clone)]
pub(crate) struct Own {
    pub spindle_on: bool,
    pub rates: Rates,
    pub tool: Option<u32>,
    pub frame: Frame,
}

impl Interp<'_> {
    pub(crate) fn own(&self) -> Own {
        Own {
            spindle_on: self.st.spindle_on,
            rates: self.st.rates.clone(),
            tool: self.st.tool,
            frame: self.reach.at,
        }
    }

    pub(crate) fn set_own(&mut self, o: Own) {
        (
            self.st.spindle_on,
            self.st.rates,
            self.st.tool,
            self.reach.at,
        ) = (o.spindle_on, o.rates, o.tool, o.frame);
    }

    /// The error [`CROSSES`] for a move that starts at a position written with `from`; `z` is false
    /// when its Z is not known.
    pub(crate) fn comp_crosses(&self, from: &Frame, z: bool) -> Result<(), String> {
        if self.reach.crosses(from, z) {
            return Err(t(CROSSES).into());
        }
        Ok(())
    }

    /// Two or more of G40, G41 and G42 in one block: the error, and none of them is run.
    pub(crate) fn comp_group_clash(&mut self, b: &Block, gs: &[i64]) -> bool {
        let clash = gs.iter().filter(|g| matches!(g, 400 | 410 | 420)).count() > 1;
        if clash {
            self.comp_fail(b.line, t(GROUP).into());
        }
        clash
    }

    /// The block has no axis move, and the control needs one with G41, G42 and G40. The X of a FANUC
    /// dwell is a time, and the axes of a transform code are no move (#11).
    pub(crate) fn comp_lacks_move(&self, b: &Block) -> bool {
        let control = self.d.control;
        let taken = b.codes('G').any(|c| c.1 == 40 || takes_axes(control, c.1));
        control == Control::Fanuc && (taken || !has_axis(b))
    }

    /// Why a G40 that ends an offset is not followed; `None` when it is.
    pub(crate) fn comp_cancel_fault(&self, b: &Block) -> Option<&'static str> {
        if has_centre(b) {
            Some(t(VECTOR))
        } else {
            self.comp_lacks_move(b).then_some(t(NO_MOVE))
        }
    }

    /// What the block has that ends compensation, and that cannot be the move after G40 either.
    pub(crate) fn comp_block_fault(
        &self,
        b: &Block,
        ms: &[i64],
        gs: &[i64],
        home: bool,
        axes: bool,
    ) -> Option<&'static str> {
        let moves = matches!(self.st.motion, Some(0 | 10 | 20 | 30));
        if ms.contains(&60) || (self.d.linuxcnc_family() && ms.contains(&610)) {
            Some(t("comp_words.tool_change"))
        } else if gs.iter().any(|g| matches!(g, 180 | 190)) {
            // An alarm on FANUC (p.129), also when G17 is back before the next move.
            Some(t("comp_words.change_from_g17_g18"))
        } else if home && axes {
            Some(t("comp_words.g28_g30_g53"))
        } else if axes && has_axis(b) && !moves {
            Some(t("comp_words.move_not_g0_g1"))
        } else {
            None
        }
    }

    /// A code that moves nothing here, and that is not taken while compensation is on. In the block
    /// of G40, or after it, compensation is off.
    pub(crate) fn comp_mode_fault(&self, ms: &[i64], gs: &[i64]) -> Option<&'static str> {
        let g = |codes: &[i64]| gs.iter().any(|g| codes.contains(g));
        let m = |codes: &[i64]| ms.iter().any(|m| codes.contains(m));
        if gs.iter().any(|g| matches!(g, 540..=599)) {
            // An alarm on LinuxCNC (p.955) and PathPilot (KB 1100MX p.12), also for the offset in
            // force. No fact says what the others do with the offset path.
            return Some(t("comp_words.work_offset_g54_g59_3"));
        }
        if gs.iter().any(|g| matches!(g, 730 | 740 | 760 | 810..=890)) {
            // An alarm on LinuxCNC (p.963) and PathPilot (KB 1100MX p.16), with or without an axis.
            return Some(t("comp_words.canned_cycle"));
        }
        match self.d.control {
            // Haas p.249: no stop and no end; p.344: no G103.
            Control::Haas if m(&[0, 10, 20, 300]) => Some(t("comp_words.m0_m1_m2_m30")),
            Control::Haas if g(&[1030]) => Some("G103"),
            // FANUC p.145: a program ends with compensation off.
            Control::Fanuc if m(&[20, 300]) => Some(t("comp_words.m2_m30")),
            _ => None,
        }
    }

    /// Why a move to `to` is not followed, by the words of its block and its programmed end: the
    /// offset can bring the tool centre back inside the range that is simulated (#108).
    pub(crate) fn comp_move_fault(
        &self,
        b: &Block,
        line: bool,
        to: [Option<f64>; 3],
    ) -> Result<(), String> {
        // FANUC p.165: I, J or K on G0 or G1 sets the offset vector. Not followed.
        if line && has_centre(b) {
            return Err(t("comp_words.straight_move_while_compensation").into());
        }
        if !to.into_iter().flatten().all(in_range) {
            return Err(tr!(
                "comp_words.move_goes_more_mm",
                max_coord_mm = MAX_COORD_MM
            ));
        }
        Ok(())
    }

    /// Why the first move after G41 or G42 is not a lead-in for the control.
    pub(crate) fn comp_lead_in_fault(
        &self,
        path: &Path,
        kind: MoveKind,
        r: f64,
    ) -> Option<&'static str> {
        let length = path.length();
        // FANUC p.129, Haas p.362 and PathPilot (KB Post Processor Guidelines p.1): not an arc.
        if matches!(path, Path::Arc { .. }) {
            return Some(t("comp_words.compensation_engaged_arc"));
        }
        match self.d.control {
            // PathPilot (the same page): G1, and longer than the radius.
            Control::Tormach if kind == MoveKind::Rapid => {
                Some(t("comp_words.lead_move_g0_pathpilot"))
            }
            // Haas: the Workbook (p.73) takes G00 or G01, and 96-8210 (p.256) names a G01 move only.
            // Refused, so that no program passes on a guess (#108).
            Control::Haas if kind == MoveKind::Rapid => Some(t("comp_words.lead_move_g0_haas")),
            // Haas: longer than the offset (p.364); p.256 also takes one as long.
            Control::Tormach | Control::Haas if length < r + 1e-9 => {
                Some(t("comp_words.lead_move_not_longer"))
            }
            // LinuxCNC p.951.
            Control::LinuxCnc if length < r - 1e-9 => Some(t("comp_words.lead_move_shorter_tool")),
            _ => None,
        }
    }

    /// Why a straight move after G40 is no lead-out. Haas: 96-8210 (p.256) asks for the same rules as
    /// at the start, so for G1, and the Workbook (p.73) takes G00 too. Refused, as for the lead-in
    /// (#108, #235). Or its `length` is too short for the control: LinuxCNC p.950,
    /// PathPilot KB 1100MX p.12, and Haas p.364 (p.256 also takes one as long as the offset).
    pub(crate) fn comp_lead_out_fault(
        &self,
        kind: MoveKind,
        length: f64,
        r: f64,
    ) -> Option<&'static str> {
        if self.d.control == Control::Haas && kind == MoveKind::Rapid {
            Some(t("comp_words.lead_out_g0_haas"))
        } else if self.d.linuxcnc_family() && length < 2.0 * r - 1e-9 {
            Some(t("comp_words.move_after_g40_shorter"))
        } else if self.d.control == Control::Haas && length < r + 1e-9 {
            Some(t("comp_words.move_after_g40_not"))
        } else {
            None
        }
    }

    /// The number of the D word of the block, and the radius of that tool of the tool table;
    /// `None` for a `D0` that starts no offset.
    pub(crate) fn comp_radius(&self, b: &Block) -> Result<Option<(u32, f64)>, String> {
        // The offset path is made from programmed points, not from where they are put (#11).
        if self.st.transform.kind != Kind::Off {
            let name = self.st.transform.name();
            return Err(tr!("comp_words.force_no_transform_followed", name = name));
        }
        // LinuxCNC refuses G19 (p.951) and Haas takes arcs in G17 only (p.371); G18 is not
        // followed here.
        if self.st.plane != 17 {
            return Err(t("comp_words.compensation_followed_g17_only").into());
        }
        let family = self.d.linuxcnc_family();
        let zero_is_off = matches!(self.d.control, Control::Haas | Control::Fanuc);
        let n = match b.word('D').map(|w| w.value) {
            // LinuxCNC p.950, PathPilot KB 1100MX p.12: without D, the tool in the spindle.
            // T0 is an empty spindle or a tool, by the kind of tool changer (LinuxCNC p.996).
            None if family => match self.st.tool.ok_or(t("comp_words.no_word_no_tool"))? {
                0 => return Err(t("comp_words.no_word_tool_loaded").into()),
                n => n,
            },
            // Haas needs D (p.249); on FANUC (p.131) and Centroid (p.192) it is modal, and the
            // number of an earlier block is not kept here.
            None => return Err(t("comp_words.no_word_g41_g42").into()),
            // Haas: D0 is no offset (p.252). FANUC: only a D that is not zero starts the offset
            // (p.129).
            Some(Some(v)) if v == 0.0 && zero_is_off => return Ok(None),
            // LinuxCNC: D0 depends on the tool changer (p.950). PathPilot: an alarm (p.12).
            Some(Some(0.0)) => {
                return Err(tr!("comp_words.d0_not_followed", control = self.d.name));
            }
            Some(Some(v)) if v > 0.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) => v as u32,
            Some(_) => return Err(t("comp_words.word_not_tool_number").into()),
        };
        // LinuxCNC p.951: D is a tool of the tool table.
        match self.o.tools.get(&n) {
            Some(tool) => Ok(Some((n, tool.comp_radius()))),
            None => Err(tr!("comp_words.not_tool_tool_table", number = n)),
        }
    }
}
