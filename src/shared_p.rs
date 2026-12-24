//! One P that two codes of a block can take, numbers of an offset, of a reference point or of turns
//! that are not whole, and an R beside a dwell that nothing takes (#104).
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::catalog::{t, tr};
use crate::comments::quote;
use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;
use crate::mazak::is_cycle;
use crate::mazak_words::whole;
use crate::words::has_axis;

/// An M code that takes a P on this control, times ten. LinuxCNC p.980 to p.982; PathPilot KB 1100MX
/// p.21; Haas 96-8210 p.473, p.479 and p.480; Mach4 p.84 and p.85; grblHAL p.19 and p.20. The P of an
/// M66 with an E is of another code. Not here: the calls, which have their own check (`calls.rs`),
/// and coolant codes with an option, because `G4 P2. M8` is an ordinary block.
fn m_takes_p(c: Control, b: &Block, m: i64) -> bool {
    let n = m / 10;
    let named = match c {
        Control::LinuxCnc => matches!(n, 19 | 50..=53 | 62..=66),
        Control::Tormach => matches!(n, 50 | 51 | 64..=66),
        Control::Haas => matches!(n, 19 | 50 | 59 | 69),
        Control::Mach4 => matches!(n, 62..=66),
        Control::GrblHal => matches!(n, 56 | 62..=66),
        _ => false,
    };
    m % 10 == 0 && named && !(n == 66 && b.has('E'))
}

/// A cycle that dwells for its P, times ten.
fn dwells(g: i64) -> bool {
    matches!(g, 760 | 820 | 880 | 890)
}

impl Interp<'_> {
    /// The first M code of the block that takes a P.
    pub(crate) fn m_with_p(&self, b: &Block) -> Option<String> {
        let mut ms = b.codes('M').map(|c| c.1);
        let m = ms.find(|m| m_takes_p(self.d.control, b, *m))?;
        Some(format!("M{}", fmt_code(m)))
    }

    /// A G code that takes a P on this control, but for a work offset and an arc: a dwell with no X
    /// time, a path mode (LinuxCNC p.955, PathPilot KB 1100MX p.13, Centroid CNC12 mill manual p.254),
    /// G30 (FANUC D74F-0210-PB11/02.1 p.153, Centroid p.247, Mach4 p.37), FANUC G8 (p.145), Haas G103
    /// and G187 (96-8210 p.424 and p.447), and a cycle that dwells.
    fn g_takes_p(&self, b: &Block, g: i64) -> bool {
        let c = self.d.control;
        match g {
            40 => !(self.x_is_dwell_time(b) && b.has('X')),
            80 => c == Control::Fanuc,
            300 => matches!(c, Control::Fanuc | Control::Centroid | Control::Mach4),
            640 => self.d.linuxcnc_family() || c == Control::Centroid,
            1030 | 1870 => c == Control::Haas,
            g => dwells(g) && self.d.runs_cycle(g),
        }
    }

    /// The codes that can take the one P of the block, without a work offset and the turns of an arc.
    /// A cycle in force that dwells counts where the block drills.
    fn p_takers(&self, b: &Block) -> Vec<String> {
        let gs = b.codes('G').map(|c| c.1);
        let mut found: Vec<i64> = gs.filter(|g| self.g_takes_p(b, *g)).collect();
        if let Some(m) = self.st.motion.filter(|m| self.g_takes_p(b, *m))
            && dwells(m)
            && self.runs_kept_cycle(b)
        {
            found.push(m);
        }
        found.sort_unstable();
        found.dedup();
        let names = found.iter().map(|g| format!("G{}", fmt_code(*g)));
        names.chain(self.m_with_p(b)).collect()
    }

    /// The checks of this file on a block whose modes are set and whose motion has not run.
    pub(crate) fn numbers_and_shared_words(&mut self, b: &Block, gs: &[i64]) {
        self.length_number(b, gs);
        self.dwell_r(b, gs);
        let takers = self.p_takers(b);
        self.reference_number(b, gs, &takers);
        // The P of a work offset has its own checks (`check_shared_p`, `offset_p.rs`).
        let offset = b.has_code(('G', 541)) || (self.mach() && b.has_code(('G', 590)));
        if let [one, two, ..] = &takers[..]
            && b.has('P')
            && !offset
        {
            // A time, an output or a tolerance: no cut depends on it.
            let text = tr!("shared_p.no_cut", one = one, two = two);
            self.once(b.line, Severity::Warning, "shared-word", text);
        }
        // Both P are on PathPilot (KB 1100MX p.13), and a G64 alone is an ordinary block.
        let path = b.has_code(('G', 541)) && b.has_code(('G', 640)) && b.has('P');
        if path && self.d.control == Control::Tormach {
            let text = t("shared_p.offset_or_g64").into();
            self.once(b.line, Severity::Warning, "shared-word", text);
        }
    }

    /// The count of turns of an arc on LinuxCNC and PathPilot. It is whole (LinuxCNC p.933), and with
    /// another code of the block that takes a P no fact says whose it is; P1 is the same path.
    pub(crate) fn arc_turns(&self, b: &Block, p: f64) -> Result<f64, String> {
        if !self.d.linuxcnc_family() {
            return Err(t("arc.arc_not_simulated_control").into());
        }
        if let Some(code) = self.p_takers(b).first().filter(|_| p != 1.0) {
            return Err(tr!("shared_p.turns_or_code", code = code));
        }
        if p < 1.0 || !b.word('P').is_some_and(|w| whole(&w.raw)) {
            return Err(t("shared_p.turns_not_whole").into());
        }
        Ok(p)
    }

    /// The H of G43 and G44 is the number of an offset or a tool: LinuxCNC (p.952) and PathPilot (KB
    /// 1100MX p.12) refuse one that is not whole or is below zero. The same on the others is our
    /// choice, as for T.
    fn length_number(&mut self, b: &Block, gs: &[i64]) {
        let on = gs.iter().any(|g| matches!(g, 430 | 440));
        // G10 and the macro calls have an H of their own.
        let other = gs.iter().any(|g| matches!(g, 100 | 650 | 660));
        let Some(w) = b.word('H').filter(|_| on && !other) else {
            return;
        };
        if !whole(&w.raw) || w.value.is_some_and(|h| h < 0.0) {
            let text = tr!("shared_p.length_not_whole", word = quote(&w.raw));
            self.issue(b.line, Severity::Error, "length-offset", text);
        }
    }

    /// The P of a G30 names a reference point: P2 to P4 on FANUC (D74F-0210-PB11/02.1 p.153) and Mach4
    /// (p.37), and P1 is that of G28 on Centroid (CNC12 mill manual p.247). On the others a number that
    /// is not whole names none either.
    fn reference_number(&mut self, b: &Block, gs: &[i64], takers: &[String]) {
        let other = takers.iter().any(|code| code != "G30") || b.has_code(('G', 541));
        let Some(w) = b.word('P').filter(|_| gs.contains(&300) && !other) else {
            return;
        };
        let known = match self.d.control {
            Control::Fanuc | Control::Mach4 => 2.0..=4.0,
            _ => 1.0..=f64::INFINITY,
        };
        if !whole(&w.raw) || !w.value.is_some_and(|p| known.contains(&p)) {
            let word = quote(&w.raw);
            let text = match self.d.control {
                Control::Fanuc | Control::Mach4 => tr!("shared_p.reference_2_to_4", word = word),
                _ => tr!("shared_p.reference_not_whole", word = word),
            };
            self.issue(b.line, Severity::Error, "machine-move", text);
        }
    }

    /// An R in a dwell block that moves nothing. With a cycle in force it is an error of the cycle
    /// checks, but for the X or U time of Mach4; under G2 or G3 it is one of the arc on the controls
    /// that `arc_without_end` and grblHAL's check have.
    fn dwell_r(&mut self, b: &Block, gs: &[i64]) {
        let axes = has_axis(b) && !self.x_is_dwell_time(b);
        let machine = |g: &i64| matches!(g, 280 | 300 | 530);
        if !gs.contains(&40) || !b.has('R') || axes || gs.iter().any(machine) {
            return;
        }
        let told = match self.st.motion {
            Some(m) if is_cycle(m) => !(self.mach4_dwell(b) && b.has('X')),
            Some(20 | 30) => !self.mach() && self.d.control != Control::Mazak,
            _ => false,
        };
        let ms: Vec<i64> = b.codes('M').map(|c| c.1).collect();
        if !told && !self.r_of_another(&ms, gs) {
            self.not_read(b, 'R', &tr!("unused_words.beside", code = 4));
        }
    }
}
