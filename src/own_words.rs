//! Words that belong to no motion of their block, or to another code than the motion in force (#108,
//! #109, #110): the axis words of G5.1, G43.1 and G50.1, the Q of M61, R or a centre on a straight
//! move, an R arc with no end, and an arc with an R and a centre that do not agree. And the codes
//! that the Mach facts do not name.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words; the comparison of two arcs is plane geometry.

use nc_lint::token::Block;

use crate::arc::turn;
use crate::catalog::{f4, t, tr};
use crate::comp::Path;
use crate::dialect::{Control, LCNC_RADIUS};
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak::is_cycle;
use crate::mazak_words::whole;
use crate::words::{has_axis, has_centre, has_comma};

/// A code that takes the axis words of its block, or moves the tool, times ten.
fn moves(g: i64) -> bool {
    matches!(
        g,
        0 | 10 | 20 | 30 | 280 | 300 | 530 | 730 | 740 | 760 | 810..=890
    )
}

/// A motion of LinuxCNC and PathPilot that [`moves`] does not have, times ten: the splines G5, G5.1
/// and G5.2 (LinuxCNC p.938, p.939), and G33 and G33.1 (p.946, p.948; PathPilot KB 1100MX p.4). A
/// probing move ends its block before.
fn lcnc_motion(g: i64) -> bool {
    matches!(g, 50 | 51 | 52 | 330 | 331)
}

/// The arc from `start` to `end` about `centre`, in the axes of the plane: its middle point, and how
/// far its two radii differ.
fn middle(start: [f64; 2], end: [f64; 2], centre: [f64; 2], ccw: bool) -> ([f64; 2], f64) {
    let from = [start[0] - centre[0], start[1] - centre[1]];
    let to = [end[0] - centre[0], end[1] - centre[1]];
    let (r0, r1) = (from[0].hypot(from[1]), to[0].hypot(to[1]));
    let (a0, a1) = (from[1].atan2(from[0]), to[1].atan2(to[0]));
    let half = turn(a0, a1, ccw) / 2.0;
    let at = if ccw { a0 + half } else { a0 - half };
    let r = (r0 + r1) / 2.0;
    (
        [centre[0] + r * at.cos(), centre[1] + r * at.sin()],
        (r0 - r1).abs(),
    )
}

impl Interp<'_> {
    /// The checks of a block whose modes are set and whose motion has not run. True: its axis words
    /// belong to a code that moves nothing.
    pub(crate) fn own_words(&mut self, b: &Block, ms: &[i64], gs: &[i64]) -> bool {
        // A cycle goes on from the count of zero itself (`cycles.rs`).
        let ends = |g: &i64| matches!(g, 0..=30 | 280 | 300 | 510 | 511 | 530 | 680 | 800);
        if gs.iter().any(ends) || !self.st.motion.is_some_and(is_cycle) {
            self.settle_zero_count();
        }
        self.check_m61(b, ms);
        self.mach_unnamed(b, ms, gs);
        self.arc_without_end(b, ms, gs);
        self.words_of_no_move(b, gs)
    }

    /// The number of the T word of the block. A number that is not whole from zero up names no tool
    /// (below zero is an error on LinuxCNC, p.996, and PathPilot, KB 1100MX p.22): `Err`, reported.
    pub(crate) fn tool_number(&mut self, b: &Block) -> Result<Option<u32>, ()> {
        let Some((word, t)) = b.word('T').and_then(|w| Some((w, w.value?))) else {
            return Ok(None);
        };
        if whole(&word.raw) && (0.0..=f64::from(u32::MAX)).contains(&t) {
            return Ok(Some(t as u32));
        }
        let text = tr!(
            "own_words.not_tool_number",
            word = crate::comments::quote(&word.raw)
        );
        self.issue(b.line, Severity::Error, "tool-word", text);
        Err(())
    }

    /// Q is the tool number, from zero up (LinuxCNC p.982, PathPilot KB 1100MX p.21). Without it, no
    /// tool is known afterwards (`name_loaded_tool`).
    fn check_m61(&mut self, b: &Block, ms: &[i64]) {
        if self.d.linuxcnc_family() && ms.contains(&610) {
            let q = b.word('Q').filter(|w| whole(&w.raw)).and_then(|w| w.value);
            if !q.is_some_and(|q| (0.0..=f64::from(u32::MAX)).contains(&q)) {
                let text = t("own_words.m61_needs_tool_number");
                self.issue(b.line, Severity::Error, "tool-word", text.into());
                self.st.tool = None;
            }
        }
    }

    /// Mach3 and Mach4: codes that are read for other controls, and that no Mach fact names.
    fn mach_unnamed(&mut self, b: &Block, ms: &[i64], gs: &[i64]) {
        if !self.mach() {
            return;
        }
        let name = self.d.name;
        for m in ms.iter().filter(|m| matches!(m, 610 | 720)) {
            let text = tr!("own_words.m_not_in_facts", code = fmt_code(*m), name = name);
            self.once(b.line, Severity::Error, "code-not-interpreted", text);
        }
        for g in gs.iter().filter(|g| matches!(g, 80 | 611 | 1030 | 1870)) {
            let text = tr!("own_words.g_not_in_facts", code = fmt_code(*g), name = name);
            self.once(b.line, Severity::Warning, "code-not-in-facts", text);
        }
        // Beside an arc or a cycle in its own block it is reported in `mach_lost_motion`.
        if gs.contains(&530)
            && !matches!(self.st.motion, Some(0 | 10))
            && !gs.iter().any(|g| *g != 530 && moves(*g))
        {
            if self.d.control == Control::Mach3 {
                let text = t("own_words.g53_needs_g0_g1");
                self.issue(b.line, Severity::Error, "no-motion-mode", text.into());
            } else {
                let text = t("own_words.g53_no_fact_mach4");
                self.issue(b.line, Severity::Warning, "no-motion-mode", text.into());
            }
        }
    }

    /// G2 or G3 with R, or with the P of a G2 or G3 in the block, and no end and no centre word: no
    /// arc can be made (LinuxCNC p.937, PathPilot KB 1100MX p.6; an R arc is no full circle on Haas,
    /// 96-8210 p.359, FANUC, D74F-0210 p.101, and Centroid, p.242). Mach and grblHAL have their own
    /// check; on Mazak such an R arc moves nothing (p.52).
    fn arc_without_end(&mut self, b: &Block, ms: &[i64], gs: &[i64]) {
        let own = self.mach() || self.d.is_grbl_family() || self.d.control == Control::Mazak;
        let arc = matches!(self.st.motion, Some(20 | 30));
        if own || !arc || has_axis(b) || has_centre(b) || gs.iter().any(|g| is_cycle(*g)) {
            return;
        }
        let named = gs.iter().any(|g| matches!(g, 20 | 30));
        let p = named && b.has('P') && !self.arc_p_taken(ms, gs);
        if p || (b.has('R') && !self.r_of_another(ms, gs)) {
            let text = t("own_words.arc_no_end");
            self.issue(b.line, Severity::Error, "arc", text.into());
        }
    }

    /// The P is that of another code: a G code that takes a P on this control (LinuxCNC p.937, p.941
    /// and p.955; PathPilot KB 1100MX p.8 and p.13; FANUC D74F-0210 p.106, p.139, p.145, p.153 and
    /// p.160; Centroid p.244, p.247, p.253 and p.254; Haas 96-8210 p.366, p.387, p.424, p.441 and p.447), a
    /// call, or an M code that does. LinuxCNC p.980 to p.982 and p.987 (M100 to
    /// M199); PathPilot KB 1100MX p.7 (M7 and M8, with an option) and p.21; Centroid CNC12 mill
    /// manual p.228, p.285 to p.301; Haas 96-8210 p.472 to p.496, Workbook p.122 to p.131. No FANUC
    /// fact names a P but that of a call.
    fn arc_p_taken(&self, ms: &[i64], gs: &[i64]) -> bool {
        let of_m = |m: i64| match (self.d.control, m / 10) {
            (_, 98 | 99) => true,
            (Control::LinuxCnc, n) => matches!(n, 19 | 50..=53 | 62..=66 | 100..=199),
            (Control::Tormach, n) => matches!(n, 7 | 8 | 50 | 51 | 64..=66),
            (Control::Centroid, n) => {
                matches!(n, 93 | 105 | 106 | 115 | 116 | 123 | 125 | 126 | 295 | 299)
            }
            (Control::Haas, n) => matches!(
                n,
                8 | 19 | 29 | 34..=36 | 46 | 50 | 59 | 69..=71 | 83 | 93 | 96 | 97 | 109 | 138
                    | 161..=163 | 183 | 300
            ),
            _ => false,
        };
        // G10 is an error of its own on each of them.
        let of_g = |g: i64| match self.d.control {
            _ if matches!(g, 40 | 100) => true,
            Control::LinuxCnc => g == 640,
            Control::Tormach => matches!(g, 541 | 640),
            Control::Fanuc => matches!(g, 80 | 300 | 510 | 541),
            Control::Centroid => matches!(g, 300 | 540 | 640),
            Control::Haas => matches!(g, 510 | 1030 | 1540 | 1870),
            _ => false,
        };
        ms.iter().any(|m| of_m(*m)) || gs.iter().any(|g| of_g(*g))
    }

    /// The R is that of another code: the angle of M19 (LinuxCNC p.980, PathPilot KB 1100MX p.7,
    /// Haas p.473; no fact gives M19 an R on the others) or G68, a value of G10, the level of FANUC
    /// G5.1 (B-64694EN-2/01 p.208), the path deviation of PathPilot G64 (KB G64/M59 Guide p.1).
    fn r_of_another(&self, ms: &[i64], gs: &[i64]) -> bool {
        let control = self.d.control;
        let angle = self.d.linuxcnc_family() || control == Control::Haas;
        (angle && ms.contains(&190))
            || gs.iter().any(|g| match g {
                100 | 680 => true,
                51 => control == Control::Fanuc,
                640 => control == Control::Tormach,
                _ => false,
            })
    }

    /// A motion that needs no axis word: a full circle, and G33.1.
    pub(crate) fn runs_without_axis(&self, b: &Block, gs: &[i64]) -> bool {
        match self.st.motion {
            Some(20 | 30) => has_centre(b),
            Some(331) => gs.contains(&331),
            _ => false,
        }
    }

    /// G53, G28 or G30 (`g`), with the checks of its words.
    pub(crate) fn machine_move(&mut self, b: &Block, g: i64) {
        self.inverse_g53(b, g);
        self.home_or_machine(b, g);
        self.words_on_a_line(b);
    }

    /// The axis words of a code that sets a mode or an offset. Mach and Mazak have their own check,
    /// FANUC its G50.1 (`transform_codes.rs`) and grblHAL its G43.1 (`grbl.rs`).
    fn words_of_no_move(&mut self, b: &Block, gs: &[i64]) -> bool {
        let control = self.d.control;
        if self.mach() || control == Control::Mazak {
            return false;
        }
        // G43.1 lets no motion run beside it.
        let runs = gs.contains(&431) && self.runs_without_axis(b, gs);
        if !has_axis(b) && !runs {
            return false;
        }
        let own = |g: &&i64| match **g {
            51 => !self.d.linuxcnc_codes(),
            431 => !self.d.is_grbl_family(),
            501 => control != Control::Fanuc,
            _ => false,
        };
        let found = gs.iter().filter(own).find(|g| !runs || **g == 431);
        let Some(&g) = found else {
            return false;
        };
        if g == 431 && self.d.linuxcnc_family() {
            let motion = runs || gs.iter().any(|g| moves(*g) || lcnc_motion(*g));
            self.length_offset(b, motion);
            return true;
        }
        let text = tr!(
            "own_words.axis_words_beside",
            code = fmt_code(g),
            name = self.d.name
        );
        self.issue(b.line, Severity::Error, "not-simulated", text);
        self.unknown_axes(b);
        true
    }

    /// G43.1 on LinuxCNC and PathPilot: its axis words are the new tool length offset. Nothing moves,
    /// and a motion in the same block is an error (LinuxCNC p.952).
    fn length_offset(&mut self, b: &Block, motion: bool) {
        let value = |l: char| b.word(l).and_then(|w| w.value).unwrap_or(0.0);
        if motion {
            let text = t("own_words.g43_1_with_motion");
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
            self.unknown_axes(b);
        } else if value('X') != 0.0 || value('Y') != 0.0 {
            let text = t("own_words.g43_1_xy_offset");
            self.issue(b.line, Severity::Error, "not-simulated", text.into());
        } else {
            let text = t("own_words.g43_1_length_offset");
            self.once(b.line, Severity::Warning, "length-offset", text.into());
        }
    }

    /// R, I, J or K on a G0 or G1 that moves, or on a G53, G28 or G30, where no fact names them.
    /// On Haas the R of a G1 rounds the corner (96-8210 p.246), and FANUC and Haas have a corner word after a comma (D74F-0210 p.131, 96-8210 p.357).
    /// No fact gives the words a meaning on the others; perhaps a G2 or G3 was meant. Cutter
    /// compensation reports the I, J and K that it does not follow, and Mazak its comma words.
    pub(crate) fn words_on_a_line(&mut self, b: &Block) {
        let codes = |l: char| b.codes(l).map(|c| c.1).collect::<Vec<_>>();
        let (ms, gs) = (codes('M'), codes('G'));
        // The words are those of an arc or a cycle beside a G53, G28 or G30, which grblHAL's own
        // check refuses (`grblhal_block.rs`).
        let straight = |g: &i64| matches!(g, 0 | 10 | 280 | 300 | 530) || !moves(*g);
        if self.d.control == Control::GrblHal && !gs.iter().all(straight) {
            return;
        }
        let corner = self.d.control == Control::Mazak && has_comma(&b.text);
        let r = b.has('R') && !corner && !self.r_of_another(&ms, &gs);
        // Only the findings of this block, the last ones: a look through all of them on each move
        // makes the time grow with their square. An earlier run of the line ends in this finding.
        let told = || {
            let last = self.out.issues.iter().rev();
            let mut here = last.take_while(|i| i.line == b.line && i.rule != "not-simulated");
            here.any(|i| i.rule == "cutter-comp")
        };
        let centre = has_centre(b) && !corner && !told();
        if !r && !centre {
            return;
        }
        let words: Vec<&str> = (b.words.iter())
            .filter(|w| (r && w.letter == 'R') || (centre && matches!(w.letter, 'I'..='K')))
            .map(|w| w.raw.as_str())
            .collect();
        let text = tr!(
            "own_words.on_straight_move",
            words = crate::comments::quote(&words.join(" "))
        );
        self.issue(b.line, Severity::Error, "not-simulated", text);
    }

    /// An arc `round` made from the R of its block, which has a centre word too: `centre` in the
    /// axes of the plane, `start` and `end` as well. Haas uses the centre and not the R (Workbook
    /// p.41), Mazak the R (p.52), and for the others no fact says which. So the two must give one
    /// arc, within LinuxCNC's limits for the radii of an arc.
    pub(crate) fn two_centres(
        &mut self,
        line: usize,
        round: &Path,
        [start, end, centre]: [[f64; 2]; 3],
        ccw: bool,
    ) -> Result<(), String> {
        let Path::Arc { r0, .. } = *round else {
            return Ok(());
        };
        if self.d.control == Control::Mazak {
            return Ok(());
        }
        // The scaling makes the gap between the two larger or smaller, so it is not compared.
        if self.st.transform.factors() != [1.0; 3] {
            return Err(t("own_words.scaled_r_and_centre").into());
        }
        let (at, misfit) = middle(start, end, centre, ccw);
        let by_r = round.point(0.5);
        let gap = (at[0] - by_r[0]).hypot(at[1] - by_r[1]).max(misfit);
        if LCNC_RADIUS.refuses(r0, r0 + gap, false) {
            return Err(tr!(
                "own_words.two_different_arcs",
                gap = f4(gap),
                name = self.d.name
            ));
        }
        let text = tr!("own_words.arcs_agree", name = self.d.name);
        self.once(line, Severity::Warning, "arc", text);
        Ok(())
    }
}
