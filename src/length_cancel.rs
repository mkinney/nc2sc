//! A cut whose tool length offset is cancelled or not known, and an H that is not the tool number
//! (#114, #154, #216). The lengths are not simulated: a program is run as if the offset of its tool
//! is always in force. After a G49 that is not true any more, so a cut there may go deeper by the
//! length of the tool. A program that never takes an offset is left alone, and so are SINUMERIK, which
//! refuses another D, and Grbl, which has no G43. On Okuma the codes are G56 and G53, and a move of Z
//! after G53 is the error `tool-length` (`okuma_motion.rs`), so only the other cuts come here.
//! Provenance: ncfacts claims, page-checked, in our own words. G49 cancels G43 and G44: LinuxCNC
//! 2.9.7 p.953, PathPilot KB 1100MX p.13, FANUC B-64694EN-2/01 p.114, Haas 96-8210 p.387, Centroid
//! CNC12 p.250, Mazak H740PB0041E p.127, Mach3 p.127, Mach4 p.42. So does H0: FANUC p.114, Haas
//! Workbook p.31, Centroid p.250, Mach3 p.127, Mazak p.128. Okuma G53: ME30-004-R1 p.16; H0:
//! 5228-E-R9 p.68. H0 is an offset number, not a code of the group of G43, so G43 stays on and the
//! next H takes its offset: Centroid p.193, FANUC p.114 and B-64697EN/01 p.289 (P5001#0).
//! A tool change leaves the offset as it is: LinuxCNC p.979 (M6), p.982 (M61). G28, G30 and G53 clear
//! it on FANUC: B-64694EN-2/01 p.119. A G43 with no H: [`Interp::offset_taken`].

use std::collections::BTreeMap;

use nc_lint::token::Block;

use crate::catalog::tr;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::length_carry::line_of;
use crate::length_offsets::plain;
use crate::rotary::source::Change;

/// The tool length offset, as far as the program states it.
#[derive(Debug, Clone, Default)]
pub(crate) enum Length {
    /// None was taken so far.
    #[default]
    Unused,
    /// In force since this line. `of`: the number of the tool that it is for.
    On {
        line: usize,
        of: Option<f64>,
    },
    Off(Off),
}

/// Why the offset of the tool may not be in force.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Why {
    /// G49, or an H0 that cancels.
    Cancelled,
    /// Another tool came into the spindle, and no offset was taken for it.
    OtherTool,
    /// Z went to a machine position on FANUC.
    Machine,
    /// `G43 H0`, and no fact says what it is.
    Zero,
    /// G43 with no H, and no fact says what it is.
    NoNumber,
    /// Its program on the bar has ended, and no fact says if that cancels it (`length_carry.rs`).
    Ended,
}

#[derive(Debug, Clone)]
pub(crate) struct Off {
    pub(crate) why: Why,
    /// The cancel, or the G43 that is not sure any more.
    pub(crate) line: usize,
    /// The number of the tool that the offset was for, when it can still be in force.
    of: Option<f64>,
    /// Since this line Z has been at a machine position on FANUC, which clears the offset. That
    /// stays so while another tool is in the spindle.
    cleared: Option<usize>,
    /// The tool that was in the spindle then.
    tool: Option<u32>,
    /// Z was given in G90 since: the tool is lower by its length, if it has one.
    z_given: bool,
    /// An H came since with G43 still on, and no fact says if it takes its offset.
    unsure: bool,
    /// The cut that was reported: a warning, an error.
    pub(crate) said: [bool; 2],
}

impl Off {
    pub(crate) fn new(why: Why, line: usize) -> Off {
        Off {
            why,
            line,
            of: None,
            cleared: None,
            tool: None,
            z_given: false,
            unsure: false,
            said: [false; 2],
        }
    }
}

/// The cuts before the first length offset of the program.
#[derive(Debug, Default)]
pub(crate) struct Before {
    /// The first cut of each tool.
    cuts: BTreeMap<Option<u32>, usize>,
    /// This tool was given H0: it is meant to have no length, as a reference tool.
    pub(crate) zero: Option<u32>,
}

/// What a G43, or an H alone, takes.
enum Taken {
    /// The offset with this number, or with none that can be read.
    Number(Option<f64>),
    /// That of the tool in the spindle.
    Own,
    Zero,
    Unsure(Why),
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
        self.length_of_new_tool();
        let has = |codes: &[i64]| b.codes('G').any(|c| codes.contains(&c.1));
        let h = b.word('H').and_then(|w| w.value);
        // H is modal on these: a bare one takes the place of the H in force.
        let modal = matches!(control, Control::Fanuc | Control::Haas | Control::Centroid);
        let bare = h.is_some() && modal && self.lengths.g43 && plain(b, control);
        let takes = has(on) || bare;
        self.lengths.g43 = !has(&[off]) && (self.lengths.g43 || has(on));
        if h.is_some() && (has(on) || plain(b, control)) {
            self.lengths.last_h = h;
        }
        let taken = takes.then(|| self.offset_taken(b, h));
        let mut change = Change::None;
        if has(&[off]) || matches!(taken, Some(Taken::Zero)) {
            change = Change::Cancels;
            let was_on = match &self.lengths.now {
                Length::Unused => false,
                Length::On { .. } => true,
                Length::Off(o) => o.why != Why::Cancelled || o.unsure,
            };
            if was_on {
                self.lengths.program = None;
                self.length_off(Why::Cancelled, b.line, None, None);
            } else if !has(&[off]) {
                self.lengths.before.zero = self.st.tool;
            }
        } else if self.lengths.g43
            && !has(on)
            && h_after_zero_unsure(control)
            && h.is_some_and(|h| h > 0.0)
            && plain(b, control)
            && let Length::Off(o) = &mut self.lengths.now
            && o.why == Why::Cancelled
        {
            o.unsure = true;
            change = Change::Unsure;
        } else if let Some(taken) = taken {
            change = self.take_length(b, h, taken);
        } else if has(&[431]) && self.d.linuxcnc_family() {
            // G43.1 gives the length of the tool in the spindle itself.
            change = self.take_length(b, self.st.tool.map(f64::from), Taken::Own);
        }
        self.source_of_length(change);
    }

    /// What a G43, or an H alone where it is modal, takes. With no H it is the offset of the tool in
    /// the spindle on LinuxCNC (2.9.7 p.952), PathPilot (UM10770 p.95) and grblHAL (p.9), zero on
    /// Mach3 (p.127), and on Centroid that of the H in force, which stays until another H (CNC12
    /// p.193). FANUC (p.113) and Haas (96-8210 p.380) need an H, and no fact says what they do
    /// without one; nor for Mazak and Mach4.
    fn offset_taken(&self, b: &Block, h: Option<f64>) -> Taken {
        use Control::{Centroid, GrblHal, LinuxCnc, Mach3, Tormach};
        let control = self.d.control;
        let h = match (h, control) {
            (Some(h), _) => h,
            // An H that cannot be read has its own error.
            _ if b.has('H') => return Taken::Number(None),
            (None, LinuxCnc | Tormach | GrblHal) => return Taken::Own,
            (None, Mach3) => return Taken::Zero,
            (None, Centroid) => match self.lengths.last_h {
                Some(h) => h,
                None => return Taken::Unsure(Why::NoNumber),
            },
            (None, _) => return Taken::Unsure(Why::NoNumber),
        };
        if h != 0.0 {
            Taken::Number(Some(h))
        } else if zero_cancels(control) {
            Taken::Zero
        } else if control == LinuxCnc {
            Taken::Own
        } else {
            Taken::Unsure(Why::Zero)
        }
    }

    /// The block takes an offset. `h`: the number in the block, for `rotary/source.rs`.
    fn take_length(&mut self, b: &Block, h: Option<f64>, taken: Taken) -> Change {
        self.cuts_before(&b.line.to_string());
        self.lengths.program = None;
        self.out.lengths.first.get_or_insert(b.line);
        let own = self.st.tool.map(f64::from);
        let (of, change) = match taken {
            Taken::Number(n) => (n.or(own), Change::Takes(n)),
            Taken::Own | Taken::Zero => (own, Change::Takes(h)),
            Taken::Unsure(why) => {
                self.length_off(why, b.line, None, None);
                return Change::Takes(h);
            }
        };
        self.lengths.now = Length::On { line: b.line, of };
        if let (Taken::Number(Some(h)), Some(tool)) = (taken, self.st.tool)
            && h > 0.0
            && h != f64::from(tool)
        {
            let text = tr!("length_cancel.other_number", tool = tool, h = h);
            self.note_once(b.line, "length-offset-number", text);
        }
        change
    }

    fn length_off(&mut self, why: Why, line: usize, of: Option<f64>, cleared: Option<usize>) {
        self.lengths.now = Length::Off(Off {
            of,
            cleared,
            // With no T so far on a bar: the tool that the program before left in the spindle.
            tool: self.st.tool.or(self.lengths.tool),
            ..Off::new(why, line)
        });
    }

    /// Another tool in the spindle has the offset of the one before it, until it takes its own. The
    /// tool of the offset has it again when it comes back, but not one that was cleared. Where the
    /// offset was not sure for the tool before, it is not for this one, which is told too.
    fn length_of_new_tool(&mut self) {
        let Some(tool) = self.st.tool else { return };
        if self.lengths.tool.replace(tool) == Some(tool) {
            return;
        }
        let tool = f64::from(tool);
        let (line, of, cleared) = match &mut self.lengths.now {
            Length::Unused => return,
            Length::On { line, of } => (*line, *of, None),
            Length::Off(o) if o.of.is_some() => (o.line, o.of, o.cleared),
            Length::Off(o) => {
                o.said = [false; 2];
                return;
            }
        };
        if of != Some(tool) {
            self.length_off(Why::OtherTool, line, of, cleared);
        } else if cleared.is_some() {
            self.length_off(Why::Machine, line, of, cleared);
        } else {
            self.lengths.now = Length::On { line, of };
        }
    }

    /// FANUC: Z has gone to a machine position with G28, G30 or G53, which clears its offset. It
    /// comes back in the next buffered block, or in the next one with an H, G43 or G44: a parameter
    /// decides (P5001#6, B-64694EN-2/01 p.119).
    pub(crate) fn length_cleared(&mut self, at: usize) {
        match &mut self.lengths.now {
            Length::Unused => {}
            Length::On { line, of } => {
                let (line, of) = (*line, *of);
                self.length_off(Why::Machine, line, of, Some(at));
            }
            Length::Off(o) => {
                o.cleared.get_or_insert(at);
            }
        }
    }

    /// The program takes its first offset: the tools that have cut without one can be at another
    /// height than shown, but for one that was given H0.
    pub(crate) fn cuts_before(&mut self, from: &str) {
        for (_, line) in std::mem::take(&mut self.lengths.before.cuts) {
            let text = tr!("length_cancel.cut_before", from = from, code = self.takes());
            self.issue(line, Severity::Warning, "length-cancelled", text);
        }
    }

    /// The code that takes a length offset.
    fn takes(&self) -> &'static str {
        match self.d.control {
            Control::Okuma => "G56",
            _ => "G43",
        }
    }

    /// The checks of a block that is run in the motion in force: its F in G93, and its length offset.
    pub(crate) fn feed_checks(&mut self, b: &Block) {
        self.inverse_feed(b);
        self.cut_after_cancel(b);
    }

    /// A move while the offset of the tool may not be in force. After a cancel, with a Z in G90, the
    /// tool goes to that number with its spindle and not with its tip, so a cut from there on is an
    /// error for the tool that had the offset. Else it is a warning: the tool may be where it was,
    /// FANUC can move Z at the G49 (D74F-0210-PB11/02.1 p.160), and another tool may have no length.
    /// With the offset of another tool it is an error on LinuxCNC, where a fact says that it stays.
    pub(crate) fn cut_after_cancel(&mut self, b: &Block) {
        let (absolute, tool, motion) = (self.st.absolute, self.st.tool, self.st.motion);
        let feeds = matches!(
            motion,
            Some(10 | 20 | 30 | 331 | 730 | 740 | 760 | 810..=890)
        );
        let o = match &mut self.lengths.now {
            Length::On { .. } => return,
            Length::Unused => {
                let before = &mut self.lengths.before;
                if feeds && (tool.is_none() || before.zero != tool) {
                    before.cuts.entry(tool).or_insert(b.line);
                }
                return;
            }
            Length::Off(o) => o,
        };
        o.z_given |= absolute && b.has('Z');
        let stays = self.d.control == Control::LinuxCnc;
        let sure = o.z_given
            && match o.why {
                Why::Cancelled => o.tool == tool && !o.unsure,
                Why::OtherTool => stays,
                _ => false,
            };
        if !feeds || o.said[usize::from(sure)] || o.said[1] {
            return;
        }
        o.said[usize::from(sure)] = true;
        let why = o.why;
        let from = match why {
            Why::Machine => o.cleared.unwrap_or(o.line),
            _ => o.line,
        };
        let from = match &self.lengths.program {
            Some(name) => line_of(from, name),
            None => from.to_string(),
        };
        let code = self.takes();
        let text = match (why, sure) {
            (Why::Cancelled, true) => tr!("length_cancel.cut_at_z", from = from),
            (Why::Cancelled, false) if self.d.control == Control::Okuma => {
                tr!("length_cancel.cut_unsure_okuma", from = from)
            }
            (Why::Cancelled, false) => tr!("length_cancel.cut_unsure", from = from),
            (Why::OtherTool, true) => tr!("length_cancel.other_tool_at_z", from = from),
            (Why::OtherTool, false) => {
                tr!("length_cancel.other_tool", from = from, code = code)
            }
            (Why::Machine, _) => tr!("length_cancel.after_machine", from = from),
            (Why::Zero, _) => tr!("length_cancel.zero_unsure", from = from),
            (Why::NoNumber, _) => tr!("length_cancel.no_number", from = from),
            (Why::Ended, _) => tr!("length_cancel.ended", from = from, code = code),
        };
        let severity = if sure {
            Severity::Error
        } else {
            Severity::Warning
        };
        self.issue(b.line, severity, "length-cancelled", text);
    }
}
