//! A cut after the tool length offset is cancelled, and an H that is not the tool number (#114). The
//! lengths are not simulated: a program is run as if the offset of its tool is always in force. After
//! a G49 that is not true any more, so a cut there may go deeper by the length of the tool. A program
//! that never takes an offset is left alone, and so are SINUMERIK, which refuses another D, and Grbl,
//! which has no G43. On Okuma the codes are G56 and G53, and a move of Z after G53 is the error
//! `tool-length` (`okuma_motion.rs`), so only the other cuts come here.
//! Provenance: ncfacts claims, page-checked, in our own words. G49 cancels G43 and G44: LinuxCNC
//! 2.9.7 p.953, PathPilot KB 1100MX p.13, FANUC B-64694EN-2/01 p.114, Haas 96-8210 p.387, Centroid
//! CNC12 p.250, Mazak H740PB0041E p.127, Mach3 p.127, Mach4 p.42. So does H0: FANUC p.114, Haas
//! Workbook p.31, Centroid p.250, Mach3 p.127, Mazak p.128. Okuma G53: ME30-004-R1 p.16; H0:
//! 5228-E-R9 p.68. H0 is an offset number, not a code of the group of G43, so G43 stays on and the
//! next H takes its offset: Centroid p.193, FANUC p.114 and B-64697EN/01 p.289 (P5001#0).

use nc_lint::token::Block;

use crate::catalog::tr;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::length_offsets::plain;
use crate::rotary::source::Change;

/// The tool length offset, as far as the program states it.
#[derive(Debug, Default)]
pub(crate) enum Length {
    /// None was taken so far.
    #[default]
    Unused,
    /// In force.
    On,
    Cancelled(Cancelled),
}

#[derive(Debug)]
pub(crate) struct Cancelled {
    line: usize,
    /// The tool that had the offset.
    tool: Option<u32>,
    /// Z was given in G90 since: the tool is lower by its length, if it has one.
    z_given: bool,
    /// An H came since with G43 still on, and no fact says if it takes its offset.
    unsure: bool,
    /// The cut that was reported: a warning, an error.
    said: [bool; 2],
}

/// H0 beside G43 cancels the offset. On LinuxCNC it is the offset of the tool in the spindle, and
/// for the others no fact says it.
fn zero_cancels(control: Control) -> bool {
    use Control::{Centroid, Fanuc, Haas, Mach3, Mazak, Okuma};
    matches!(control, Fanuc | Haas | Centroid | Mach3 | Mazak | Okuma)
}

/// No fact says if G43 stays on after H0 here, so an H alone after it may take its offset or not.
fn h_after_zero_unsure(control: Control) -> bool {
    matches!(control, Control::Haas | Control::Mazak | Control::Mach3)
}

impl Interp<'_> {
    /// Follows G43, G44, G43.1, G49 and H of a block, before its moves.
    pub(crate) fn follow_length(&mut self, b: &Block) {
        let control = self.d.control;
        let (on, off): (&[i64], i64) = match control {
            Control::Grbl | Control::Sinumerik => return,
            Control::Okuma => (&[560], 530),
            _ => (&[430, 440], 490),
        };
        let has = |codes: &[i64]| b.codes('G').any(|c| codes.contains(&c.1));
        let h = b.word('H').and_then(|w| w.value);
        // H is modal on these: a bare one takes the place of the H in force.
        let modal = matches!(control, Control::Fanuc | Control::Haas | Control::Centroid);
        let bare = h.is_some() && modal && self.lengths.g43 && plain(b, control);
        let takes = has(on) || bare;
        self.lengths.g43 = !has(&[off]) && (self.lengths.g43 || has(on));
        let zero = takes && h == Some(0.0) && zero_cancels(control);
        let mut change = Change::None;
        if has(&[off]) || zero {
            change = Change::Cancels;
            let was_on = match &self.lengths.now {
                Length::Unused => false,
                Length::On => true,
                Length::Cancelled(c) => c.unsure,
            };
            if was_on {
                self.lengths.now = Length::Cancelled(Cancelled {
                    line: b.line,
                    tool: self.st.tool,
                    z_given: false,
                    unsure: false,
                    said: [false; 2],
                });
            }
        } else if self.lengths.g43
            && !has(on)
            && h_after_zero_unsure(control)
            && h.is_some_and(|h| h > 0.0)
            && plain(b, control)
            && let Length::Cancelled(c) = &mut self.lengths.now
        {
            c.unsure = true;
            change = Change::Unsure;
        } else if takes || (has(&[431]) && self.d.linuxcnc_family()) {
            // G43.1 gives the length of the tool in the spindle itself.
            let own = self.st.tool.map(f64::from).filter(|_| !takes);
            change = Change::Takes(h.or(own));
            self.lengths.now = Length::On;
            if let (Some(h), Some(tool)) = (h, self.st.tool)
                && h > 0.0
                && h != f64::from(tool)
            {
                let text = tr!("length_cancel.other_number", tool = tool, h = h);
                self.note_once(b.line, "length-offset-number", text);
            }
        }
        self.source_of_length(change);
    }

    /// The checks of a block that is run in the motion in force: its F in G93, and its length offset.
    pub(crate) fn feed_checks(&mut self, b: &Block) {
        self.inverse_feed(b);
        self.cut_after_cancel(b);
    }

    /// A move after the offset is cancelled. With a Z in G90 the tool goes to that number with its
    /// spindle and not with its tip, so a cut from there on is an error for the tool that had the
    /// offset. Else it is a warning: the tool may be where it was, FANUC can move Z at the G49
    /// (D74F-0210-PB11/02.1 p.160), and another tool may have no length.
    pub(crate) fn cut_after_cancel(&mut self, b: &Block) {
        let (absolute, tool, motion) = (self.st.absolute, self.st.tool, self.st.motion);
        let Length::Cancelled(c) = &mut self.lengths.now else {
            return;
        };
        c.z_given |= absolute && b.has('Z');
        let feeds = matches!(
            motion,
            Some(10 | 20 | 30 | 331 | 730 | 740 | 760 | 810..=890)
        );
        let sure = c.z_given && c.tool == tool && !c.unsure;
        if !feeds || c.said[usize::from(sure)] || c.said[1] {
            return;
        }
        c.said[usize::from(sure)] = true;
        let from = c.line;
        let (severity, text) = if sure {
            let text = tr!("length_cancel.cut_at_z", from = from);
            (Severity::Error, text)
        } else {
            let text = match self.d.control {
                Control::Okuma => tr!("length_cancel.cut_unsure_okuma", from = from),
                _ => tr!("length_cancel.cut_unsure", from = from),
            };
            (Severity::Warning, text)
        };
        self.issue(b.line, severity, "length-cancelled", text);
    }
}
