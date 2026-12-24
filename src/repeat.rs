//! M66 in the block of a canned cycle (#110), and where the tool can be after a cycle block with a
//! repeat count of zero. The count itself is read in `cycle_hold.rs`.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::transform::{Kind, Transform};

/// What a count of zero leaves open.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Zero {
    /// The tool is where it was, or at the X or Y of such a block.
    open: [bool; 2],
    /// In polar coordinates: the radius or the angle in force is the old one or that of the block.
    polar: [bool; 2],
    /// X or Y is not known because of that, and the Z of the tool is: `sim.rs` reports a move below
    /// the top of the stock that needs its start.
    pub left: bool,
}

impl Interp<'_> {
    /// M66 has an L (wait mode) and a Q (time) of its own: LinuxCNC p.982, PathPilot KB 1100MX p.21. On
    /// Haas it is a relay with no L (96-8210 p.480); no FANUC fact names M66.
    pub(crate) fn m66_words(&self, b: &Block, m: i64) -> Result<(), String> {
        let peck = matches!(m, 730 | 830) && b.has('Q');
        let control = self.d.linuxcnc_family() || self.d.control == Control::Fanuc;
        if control && b.has_code(('M', 660)) && (b.has('L') || peck) {
            let cycle = format!("G{}", fmt_code(m));
            return Err(tr!("repeat.m66_with_l_q", cycle = cycle));
        }
        Ok(())
    }

    /// A count of zero drills nothing. Haas goes to the X and Y of the block (`l0_move`); for FANUC and
    /// Mach no fact says if the tool moves there. An axis where it makes no difference stays known: the
    /// same number in the same work offset. `before` is the transform before the block, which stays,
    /// so the next move is still the first one after it.
    pub(crate) fn zero_count(
        &mut self,
        b: &Block,
        scale: f64,
        polar: Option<[f64; 2]>,
        before: Transform,
    ) {
        for (axis, l) in ['X', 'Y'].into_iter().enumerate() {
            let step = b.word(l).and_then(|w| w.value).is_some_and(|v| v != 0.0);
            let known = self.st.pos[axis].is_some() && !self.zero.open[axis];
            if !self.st.absolute && step && !known {
                let text = tr!("repeat.zero_from_unknown", axis = l);
                self.issue(b.line, Severity::Error, "cycle", text);
            }
        }
        let was = self.zero.open;
        self.hold_xy(b, scale, before.kind);
        self.st.transform = before;
        self.maybe_there(b, polar, scale);
        let held = self.st.cycle.held;
        (self.zero.open, self.zero.polar) = match polar {
            Some(_) => ([held[0] || held[1]; 2], held),
            None => (held, [false; 2]),
        };
        // If the tool does go there, it goes at this Z.
        if (b.has('X') || b.has('Y'))
            && (self.zero.open != [false; 2] || was != [false; 2])
            && let Some(z) = self.st.transform.apply(self.st.pos)[2]
        {
            self.out.blind_z.push((b.line, z));
        }
    }

    /// The cycle ends after a count of zero: no fact says if the control keeps the polar radius and
    /// angle of that block, so a later move that needs one of them is an error.
    pub(crate) fn settle_zero_count(&mut self) {
        if let Kind::Polar { radius, angle } = &mut self.st.transform.kind {
            let [r, a] = self.zero.polar;
            *radius = radius.filter(|_| !r);
            *angle = angle.filter(|_| !a);
        }
        self.zero.polar = [false; 2];
        self.zero_place_open();
    }

    /// The next move starts from a place that is not known on the axes that are open.
    pub(crate) fn zero_place_open(&mut self) {
        let open = std::mem::take(&mut self.zero.open);
        for axis in (0..2).filter(|axis| open[*axis]) {
            self.forget(axis);
            self.zero.left = true;
        }
    }

    /// The travel check (#18) sees the X and Y of a block with a count of zero, as the tool may go
    /// there. Where the check stands does not change: the tool may be where it was, too.
    fn maybe_there(&mut self, b: &Block, polar: Option<[f64; 2]>, scale: f64) {
        if !self.reach.is_on() || !(b.has('X') || b.has('Y')) {
            return;
        }
        let mark = self.reach.mark();
        let [x, y] = self.cycle_xy(b, polar, scale);
        self.cycle_xy_written(b, polar.is_some());
        let [x, y, _] = self.st.transform.apply([x, y, None]);
        self.reach.see(b.line, [x, y, None]);
        self.reach.back_to(mark);
        let text = t("repeat.zero_in_travel_check");
        self.once(b.line, Severity::Note, "cycle", text.into());
    }
}
