//! The words of a G40, G41 or G42 block: the radius that D names, the axis move that FANUC needs in
//! the block, and the I, J and K that are not followed.
//! Provenance: what the controls do, from ncfacts in our own words (the manual page is beside each
//! rule; the manuals are named in `dialect.rs`). Our own code (#1).

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::Interp;
use crate::words::{has_axis, has_centre};

/// FANUC p.128: the blocks of G41, G42 and G40 each need an axis move.
pub(crate) const NO_MOVE: &str =
    "FANUC needs a move in X or Y in the block of G41, G42 or G40, and this block has none";
/// FANUC p.176: with I, J or K the control ends the last move at another point.
pub(crate) const VECTOR: &str = "I, J or K with G40, or on the move after it, is not followed";

/// LinuxCNC p.920, PathPilot (KB Post Processor Guidelines p.1), Haas p.20 and Centroid p.240: one
/// G word of a modal group per block, and G40, G41 and G42 are one group. FANUC runs the last of
/// them (FANUC America training p.115), so the path depends on the control: an error here.
pub(crate) const GROUP: &str = "G40, G41 or G42 more than once in one block: they are one modal group, and the control \
     refuses the block or keeps only the last of them";

impl Interp<'_> {
    /// Two or more of G40, G41 and G42 in one block: the error, and none of them is run.
    pub(crate) fn comp_group_clash(&mut self, b: &Block, gs: &[i64]) -> bool {
        let clash = gs.iter().filter(|g| matches!(g, 400 | 410 | 420)).count() > 1;
        if clash {
            self.comp_fail(b.line, GROUP.into());
        }
        clash
    }

    /// The block has no axis move, and the control needs one with G41, G42 and G40. The X of a FANUC
    /// dwell is a time.
    pub(crate) fn comp_lacks_move(&self, b: &Block) -> bool {
        let moves = has_axis(b) && !b.has_code(('G', 40));
        self.d.control == Control::Fanuc && !moves
    }

    /// Why a G40 that ends an offset is not followed; `None` when it is.
    pub(crate) fn comp_cancel_fault(&self, b: &Block) -> Option<&'static str> {
        if has_centre(b) {
            Some(VECTOR)
        } else {
            self.comp_lacks_move(b).then_some(NO_MOVE)
        }
    }

    /// The number of the D word of the block, and the radius of that tool of the tool table.
    pub(crate) fn comp_radius(&self, b: &Block) -> Result<(u32, f64), String> {
        // LinuxCNC refuses G19 (p.951) and Haas takes arcs in G17 only (p.371); G18 is not
        // followed here.
        if self.st.plane != 17 {
            return Err("compensation is followed in G17 only, not in G18 or G19".into());
        }
        let family = self.d.linuxcnc_family();
        let zero_is_off = matches!(self.d.control, Control::Haas | Control::Fanuc);
        let n = match b.word('D').map(|w| w.value) {
            // LinuxCNC p.950, PathPilot KB 1100MX p.12: without D, the tool in the spindle.
            None if family => self.st.tool.ok_or("no D word and no tool loaded")?,
            // Haas needs D (p.249); on FANUC (p.131) and Centroid (p.192) it is modal, and the
            // number of an earlier block is not kept here.
            None => return Err("no D word in the G41/G42 block".into()),
            // Haas: D0 is no offset (p.252). FANUC: only a D that is not zero starts the offset
            // (p.129).
            Some(Some(v)) if v == 0.0 && zero_is_off => return Ok((0, 0.0)),
            // LinuxCNC: D0 depends on the tool changer (p.950). PathPilot: an alarm (p.12).
            Some(Some(0.0)) => {
                return Err(format!("D0 is not followed for {}", self.d.name));
            }
            Some(Some(v)) if v > 0.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) => v as u32,
            Some(_) => return Err("the D word is not a tool number".into()),
        };
        // LinuxCNC p.951: D is a tool of the tool table.
        match self.o.tools.get(&n) {
            Some(tool) => Ok((n, tool.comp_radius())),
            None => Err(format!(
                "D{n} is not a tool of the tool table (--tools), so its radius is not known"
            )),
        }
    }
}
