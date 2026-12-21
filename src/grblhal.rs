//! The checks of a grblHAL block (#3): the codes that its document gives to a mill, G53 with G0 or
//! G1 only, and the words that each canned cycle needs.
//! Provenance: ncfacts claims (data/ncfacts/grblhal.jsonl, page-checked; the pages are named below),
//! and for the words that a repeated cycle keeps NIST RS274NGC v3 (public), in our own words.

use nc_lint::token::Block;

use crate::cycles::CycleState;
use crate::dialect::Control;
use crate::interp::{Interp, NO_GEOMETRY, fmt_code};
use crate::issue::Severity;
use crate::words::has_axis;

/// The codes with no geometry and the work offsets that grblHAL has on a mill, times ten (p.2 to
/// p.14). G7, G8, G96 and G97 are for a lathe only (p.5, p.15).
const QUIET_G: &[i64] = &[
    40, 400, 430, 431, 490, 500, 540, 550, 560, 570, 580, 590, 591, 592, 593, 610, 930, 940, 950,
];
/// The M codes that grblHAL has without a plugin, times ten (p.16 to p.22). gcode-sim reports M72,
/// M98 and M99 by themselves.
const MILL_M: &[i64] = &[
    0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 300, 480, 490, 500, 510, 530, 560, 620, 630, 640, 650,
    660, 670, 680, 700, 720, 730, 980, 990,
];

/// The code is of the motion group (p.2).
fn is_motion(g: i64) -> bool {
    matches!(
        g,
        0 | 10 | 20 | 30 | 50 | 51 | 330 | 331 | 382..=385 | 730 | 760 | 800..=890
    )
}

impl Interp<'_> {
    /// On grblHAL, reports each code that gcode-sim would take as harmless although no fact gives it
    /// to a mill, and a G53 that is not with G0 or G1 and an axis word in its block (p.11). The
    /// interpreter reports the other codes that it does not run.
    pub(crate) fn check_hal_codes(&mut self, b: &Block) {
        if self.d.control != Control::GrblHal {
            return;
        }
        let quiet = |g: i64| NO_GEOMETRY.contains(&g) || matches!(g, 540..=599);
        let mut bad: Vec<String> = Vec::new();
        for w in &b.words {
            let (Some(v), Some((l, n))) = (w.value, w.code()) else {
                continue;
            };
            let unknown = match l {
                'G' => quiet(n) && !QUIET_G.contains(&n),
                'M' => !MILL_M.contains(&n),
                _ => continue,
            };
            // G54.04 is not G54: a code has at most one decimal.
            if (v * 10.0 - n as f64).abs() > 1e-6 {
                bad.push(crate::comments::quote(&w.raw));
            } else if unknown {
                bad.push(format!("{l}{}", fmt_code(n)));
            }
        }
        if !bad.is_empty() {
            let text = format!(
                "the grblHAL document does not give {} to a mill without a plugin: the control may refuse it, or do something that is not simulated",
                bad.join(", ")
            );
            self.issue(b.line, Severity::Error, "not-on-control", text);
        }
        // G0 to G3 cancel a cycle, also with no axis word (p.13), so its words do not stay.
        if b.codes('G').any(|c| matches!(c.1, 0 | 10 | 20 | 30)) {
            self.st.cycle = CycleState::default();
        }
        // No hole for a cycle code without an axis word, unless its cycle is in force.
        let starts = |g: &i64| self.d.runs_cycle(*g) && self.st.cycle.code != Some(*g);
        let cycle = b.codes('G').map(|c| c.1).find(starts);
        if let Some(g) = cycle.filter(|_| !has_axis(b)) {
            let text = format!("G{} needs Z and R on grblHAL", fmt_code(g));
            self.issue(b.line, Severity::Error, "cycle", text);
        }
        if b.has_code(('G', 530)) {
            let motion: Vec<i64> = b
                .codes('G')
                .map(|c| c.1)
                .filter(|g| is_motion(*g))
                .collect();
            if !matches!(motion.as_slice(), [0 | 10]) || !has_axis(b) {
                let text = "G53 must be with G0 or G1 and an axis word in its block on grblHAL";
                self.issue(b.line, Severity::Error, "not-on-control", text.into());
            }
        }
    }

    /// Why grblHAL does not run the cycle: a word that it needs (p.12) is not there. A block of the
    /// same cycle keeps the words of the one before it; another cycle code needs its own.
    pub(crate) fn hal_cycle_fault(&mut self, b: &Block, m: i64) -> Option<String> {
        if self.d.control != Control::GrblHal {
            return None;
        }
        let c = &mut self.st.cycle;
        if c.code != Some(m) {
            (c.z, c.r, c.q, c.p) = (None, None, None, None);
            c.code = Some(m);
        }
        let word = |l: char| b.word(l).and_then(|w| w.value);
        c.q = word('Q').or(c.q);
        c.p = word('P').or(c.p);
        let need = match m {
            730 | 830 if !c.q.is_some_and(|q| q > 0.0) => "a peck depth Q above zero",
            820 | 890 if !c.p.is_some_and(|p| p >= 0.0) => "a dwell time P",
            _ => return None,
        };
        Some(format!("G{} needs {need} on grblHAL", fmt_code(m)))
    }
}
