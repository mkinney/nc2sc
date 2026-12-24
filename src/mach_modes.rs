//! Mach3 and Mach4 (#4): the work offsets that the facts name, the F of each feed move in inverse
//! time (G93), an R with no axis word under a canned cycle, and the arcs and holes that a block
//! asks for and that would be left out.
//! Provenance: ncfacts claims (data/ncfacts/mach3.jsonl and mach4.jsonl, page-checked), in our own
//! words.

use crate::catalog::{t, tr};
use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mach::{NO_MOVE, OTHER_MOVE};
use crate::mazak_words::whole;
use crate::words::{has_axis, has_centre};

impl Interp<'_> {
    /// Refuses a work offset (G54 to G59.9, times ten) that no fact names. Mach3: G54 to G59, and
    /// G59 P1 to P254 (p.128; p.90 and p.113 say 255, so 255 is refused). Mach4: G54 to G59, G54.1
    /// P1 to P248, and G59 P7 to P254, the older names of those (p.45, p.29).
    pub(crate) fn mach_work_offset(&mut self, b: &Block, g: i64) {
        let name = self.d.name;
        let code = fmt_code(g);
        let p = b.word('P').and_then(|w| w.value);
        let mach4 = self.d.control == Control::Mach4;
        let (low, high, page) = match g {
            590 if p == Some(0.0) => {
                let text = t("mach_modes.g59_p0_selects_machine");
                self.issue(b.line, Severity::Error, "not-simulated", text.into());
                return;
            }
            590 if b.has('P') && mach4 => (7.0, 254.0, "p.45"),
            590 if b.has('P') => (1.0, 254.0, "p.128"),
            541 if mach4 => (1.0, 248.0, "p.45"),
            _ if g % 10 == 0 => return,
            _ => {
                let text = tr!("mach_modes.not_work_offset_facts", code = code, name = name);
                self.issue(b.line, Severity::Error, "work-offset", text);
                return;
            }
        };
        // The text is read too: P2.00000000000000001 is 2 as a floating-point number.
        let written = b.word('P').is_some_and(|w| whole(&w.raw));
        if !written || !p.is_some_and(|p| (low..=high).contains(&p)) {
            let text = tr!(
                "mach_modes.needs_whole_from",
                code = code,
                low = low,
                high = high,
                name = name,
                page = page
            );
            self.issue(b.line, Severity::Error, "work-offset", text);
        }
    }

    /// An R with no X, Y or Z while a canned cycle is in force. It holds for the next holes (Mach3
    /// p.129 and p.130). No fact says if the control also drills on it, so it is an error.
    pub(crate) fn mach_lone_r(&mut self, b: &Block, gs: &[i64]) {
        let Some(m @ (730 | 740 | 810..=890)) = self.st.motion else {
            return;
        };
        let other = |g: &i64| NO_MOVE.contains(g) || OTHER_MOVE.contains(g);
        if !self.mach() || !self.d.runs_cycle(m) || has_axis(b) || gs.iter().any(other) {
            return;
        }
        let Some(r) = b.word('R').and_then(|w| w.value) else {
            return;
        };
        self.st.cycle.r = Some(r * self.scale(b.line));
        let text = tr!(
            "mach_modes.r_with_no_axis",
            code = fmt_code(m),
            control = self.d.name
        );
        self.issue(b.line, Severity::Error, "cycle", text);
    }

    /// A block that names a canned cycle and has no X, Y, Z or R (#138). It is an error on Mach3
    /// (Using Mach3Mill, Release 1.84, p.10-26). The Mach4 Mill Programming Guide (Version 1.1, p.56
    /// to p.75) has no rule for it. Beside G28, G30 or G53, beside a code whose words are no move, and
    /// in a dwell block of Mach4 it is an error already.
    fn mach_bare_cycle(&mut self, b: &Block, gs: &[i64]) {
        let Some(m @ (730 | 740 | 810..=890)) = self.st.motion.filter(|m| gs.contains(m)) else {
            return;
        };
        let reported =
            |g: &i64| NO_MOVE.contains(g) || OTHER_MOVE.contains(g) || matches!(g, 280 | 300 | 530);
        if !self.d.runs_cycle(m) || has_axis(b) || b.has('R') || self.mach4_dwell(b) {
            return;
        }
        if gs.iter().any(reported) {
            return;
        }
        let code = fmt_code(m);
        let text = match self.d.control {
            Control::Mach3 => tr!("mach_modes.cycle_no_axis_mach3", code = code),
            _ => tr!("mach_modes.cycle_no_axis_mach4", code = code),
        };
        self.issue(b.line, Severity::Error, "cycle-no-axis", text);
    }

    /// An arc or a hole that the block asks for and that is not run. Beside G28, G30 or G53, the axis
    /// words go to the machine position (Mach3 p.128: G53 needs G0 or G1). R or P under G2 or G3
    /// with no end and no centre word is no arc (Mach3 p.121, Mach4 p.15); that P can be the P of
    /// G4, G30, G54.1, G59 or an M code. No fact says that the axis words of G50.1 (mirror off)
    /// are a move: the Mach4 facts name it for the lathe only, the Mach3 facts not at all.
    pub(crate) fn mach_lost_motion(&mut self, b: &Block, gs: &[i64]) {
        self.mach_lone_r(b, gs);
        if !self.mach() {
            return;
        }
        self.mach_bare_cycle(b, gs);
        if gs.contains(&501) && has_axis(b) {
            let text = t("mach_modes.beside_g50_1_mirror_off");
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        }
        let home = gs.iter().any(|g| matches!(g, 280 | 300 | 530));
        let cut = |g: &&i64| matches!(g, 20 | 30 | 730 | 740 | 760 | 810..=890);
        if let Some(&g) = gs.iter().find(cut).filter(|_| home) {
            let text = tr!("mach_modes.beside_g28_g30_g53", code = fmt_code(g));
            self.issue(b.line, Severity::Error, "not-simulated", text);
            return;
        }
        let other = |g: &i64| NO_MOVE.contains(g) || OTHER_MOVE.contains(g);
        let arc = matches!(self.st.motion, Some(20 | 30));
        if !arc || has_axis(b) || has_centre(b) || gs.iter().any(other) {
            return;
        }
        let other_p =
            b.codes('M').next().is_some() || gs.iter().any(|g| matches!(g, 40 | 300 | 541 | 590));
        if b.has('R') || (b.has('P') && !other_p) {
            let text = t("mach_modes.arc_no_end_centre");
            self.issue(b.line, Severity::Error, "arc", text.into());
        }
    }

    /// G41 and G42 are not run: the offset can come from P (Mach3 p.126, Mach4 p.76), and the rules
    /// of `comp_run.rs` are not written for these controls.
    pub(crate) fn mach_no_comp(&mut self, b: &Block) {
        let why = tr!("mach_modes.rules_not_simulated", control = self.d.name);
        self.comp_fail(b.line, why);
    }

    /// In G93 each block that feeds has its own F (Mach3 p.136, Mach4 p.54). A cycle feeds too:
    /// Mach3 runs none in G93 (`mach_refuses_cycle`), and no fact forbids it on Mach4.
    pub(crate) fn mach_feed(&mut self, b: &Block) {
        if !self.mach() || !self.st.said.inverse_time || b.has('F') {
            return;
        }
        let mach4 = self.d.control == Control::Mach4;
        let feeds = match self.st.motion {
            Some(10 | 20 | 30) => true,
            Some(730 | 740 | 810..=890) => mach4,
            _ => false,
        };
        if feeds {
            let (name, page) = (self.d.name, if mach4 { "p.54" } else { "p.136" });
            let text = tr!("mach_modes.feed_move_without_g93", name = name, page = page);
            self.issue(b.line, Severity::Error, "inverse-time", text);
        }
    }
}
