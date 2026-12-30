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
use crate::length_cancel::{Before, Length};
use crate::transform_codes::runs;
use crate::words::NO_GEOMETRY;

#[derive(Debug, Default)]
pub(crate) struct LengthOffsets {
    /// The first length offset of each tool, its line, and whether a second one was reported.
    first: BTreeMap<u32, (String, usize, bool)>,
    /// Whether an offset is in force (`length_cancel.rs`).
    pub(crate) now: Length,
    /// Whether G43 or G44 is on: an H0 leaves it on, G49 does not.
    pub(crate) g43: bool,
    /// The last H that is a length offset.
    pub(crate) last_h: Option<f64>,
    /// The tool in the spindle at the last block.
    pub(crate) tool: Option<u32>,
    pub(crate) before: Before,
    /// The program that the lines in `now` are of, when it is an earlier one on the bar.
    pub(crate) program: Option<String>,
    /// M2 or M30 was run.
    pub(crate) ended: bool,
}

/// Codes that give an H of their block no other meaning than a length offset: the facts of FANUC,
/// Haas and Centroid name no H for them. Each code that passes with nothing said is one: those that
/// change nothing in the simulation ([`NO_GEOMETRY`], such as the Haas G103 and G187), G5.1, and the
/// transforms that are run. G28, G30 and G53 count too: no fact says what an H does there, so a
/// second one is an error and not silence. Not here: G10, G37 and G65 have an H of their own.
pub(crate) fn plain(b: &Block, control: Control) -> bool {
    let plain_g = |g| {
        matches!(g, 0..=30 | 280 | 300 | 530 | 40 | 90 | 170..=210 | 400..=440 | 500..=520 | 540..=640 | 680..=690)
            || matches!(g, 51 | 730..=990)
            || NO_GEOMETRY.contains(&g)
            || runs(control, g)
    };
    b.codes('G').all(|c| plain_g(c.1)) && !b.codes('M').any(|c| matches!(c.1, 970..=990))
}

/// The offset that a G43.1 gives, by its axis words.
fn given(b: &Block) -> String {
    let words = "XYZABCUVWIK".chars();
    let words = words.filter_map(|l| Some((l, b.word(l)?.value?)));
    words.fold("G43.1".to_string(), |all, (l, v)| format!("{all} {l}{v}"))
}

impl Interp<'_> {
    /// Notes the length offset that a block takes for the tool in the spindle.
    pub(crate) fn note_length_offset(&mut self, b: &Block) {
        self.follow_length(b);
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
            Control::Fanuc | Control::Haas | Control::Centroid => on || plain(b, self.d.control),
            // G43.1 gives the length itself, in place of the one in force (LinuxCNC 2.9.7 p.952).
            // grblHAL refuses one that is not zero.
            Control::LinuxCnc | Control::Tormach => on || has(&[431]),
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
            _ if !on && self.d.linuxcnc_family() => given(b),
            Some(h) if h > 0.0 && h.fract() == 0.0 => format!("H{h}"),
            Some(0.0) if own => format!("H{tool}"),
            None if own && !b.has('H') => format!("H{tool}"),
            _ => return,
        };
        let first = (self.lengths.first.entry(tool)).or_insert_with(|| (h.clone(), b.line, false));
        if h == first.0 || std::mem::replace(&mut first.2, true) {
            return;
        }
        let (h1, line) = (first.0.clone(), first.1);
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
