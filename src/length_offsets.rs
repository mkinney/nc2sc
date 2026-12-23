//! A tool with two length offsets (#120). The H of a program is not used as a length: `--tool-length`
//! gives one length for each tool, so when a program uses one tool with two H numbers, its Z cannot
//! be checked against the travel for both. An H that is not the T number is allowed.
//! Provenance: our own check. H0 cancels the offset (Centroid CNC12 mill manual p.250, Mach3 p.127),
//! but on LinuxCNC it is the offset of the tool in the spindle (2.9.7 p.952, nonrandom tool changer),
//! as G43 with no H is there and on grblHAL (p.9); on Okuma G56 has the H of the length and G15
//! one of a work offset (`okuma.rs`).

use std::collections::BTreeMap;

use nc_lint::token::Block;

use crate::catalog::tr;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;

/// The first length offset of each tool, its line, and whether a second one was reported.
#[derive(Debug, Default)]
pub(crate) struct LengthOffsets(BTreeMap<u32, (u32, usize, bool)>);

/// Codes that give an H of their block no other meaning than a length offset. The facts of FANUC,
/// Haas and Centroid name no H for them, also not for G4, G9 and G60 to G64 (dwell and stops), G50
/// to G52, G68 and G69. Not here: G10, G37 and G65 have an H of their own, and G28, G30 and G53 go to
/// places of the machine.
fn plain(b: &Block) -> bool {
    let plain_g = |g| {
        matches!(g, 0..=30 | 40 | 90 | 170..=210 | 400..=440 | 500..=520 | 540..=640 | 680..=690)
            || matches!(g, 730..=990)
    };
    b.codes('G').all(|c| plain_g(c.1)) && !b.codes('M').any(|c| matches!(c.1, 970..=990))
}

impl Interp<'_> {
    /// Notes the length offset that a block takes for the tool in the spindle.
    pub(crate) fn note_length_offset(&mut self, b: &Block) {
        if !self.reach.is_on() {
            return;
        }
        let has = |codes: &[i64]| b.codes('G').any(|c| codes.contains(&c.1));
        let on = has(&[430, 440]);
        let takes = match self.d.control {
            Control::Grbl | Control::Sinumerik => false,
            Control::Okuma => has(&[560]),
            // H stays in force and needs no G43 in its block. On Mazak it has a use in a tapping
            // cycle too, and the others are only known to take it with G43.
            Control::Fanuc | Control::Haas | Control::Centroid => on || plain(b),
            _ => on,
        };
        if !takes {
            return;
        }
        let tool = self.st.tool.unwrap_or(0);
        // What H0 is on PathPilot and grblHAL is in no source here, so it is read as on LinuxCNC:
        // that hides no second offset.
        let own = on && self.d.linuxcnc_codes();
        let h = match b.word('H').and_then(|w| w.value) {
            Some(h) if h > 0.0 && h.fract() == 0.0 => h as u32,
            Some(0.0) if own => tool,
            None if own && !b.has('H') => tool,
            _ => return,
        };
        let first = (self.lengths.0).entry(tool).or_insert((h, b.line, false));
        let (h1, line, said) = *first;
        if h == h1 || said {
            return;
        }
        first.2 = true;
        let text = tr!(
            "length_offsets.two_length_offsets",
            tool = tool,
            h1 = h1,
            line = line,
            h = h
        );
        self.issue(b.line, Severity::Error, "travel-tool-length", text);
    }
}
