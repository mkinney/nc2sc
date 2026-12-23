//! The laser beam of Grbl (#25): the beam follows the motion mode, so no block says "cut starts
//! here". It burns when M3 or M4 is in force, S is above zero and the motion mode is G1, G2 or G3;
//! with M4 only while the head moves.
//! Provenance: ncfacts claims (`data/ncfacts/grbl.jsonl`: p.2, p.31, p.43, p.44) and the public
//! wiki page "Grbl v1.1 Laser Mode" (gnea/grbl); the order in a block from NIST RS274NGC v3 p.41.

use std::collections::BTreeSet;

use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Options, interpret};
use gcode_sim::issue::Severity;
use nc_lint::token::Block;

use super::{Item, Reader, Values};
use crate::codes::{Act, Process};
use crate::start::Start;

/// The errors of gcode-sim's Grbl reader for a block that the control refuses (#3), and the one
/// that ends its run: after it, no block is checked.
const REFUSED: &[&str] = &[
    "not-on-control",
    "block-refused",
    "word-format",
    "macro",
    "axis-not-simulated",
];
const ENDS_RUN: &str = "too-many-moves";

#[derive(Debug, Default)]
pub(super) struct Beam {
    /// M3 (`BeamSteady`) or M4 (`BeamMoving`), when one is in force.
    mode: Option<Act>,
    /// The S in force.
    power: Option<f64>,
    /// The user's `--cut-power`: a lower S marks the sheet and does not cut through.
    pub(super) through: Option<f64>,
    /// The lines that the control refuses: it runs nothing of them.
    pub(super) refused: BTreeSet<usize>,
    told_dark: bool,
    /// The line of a dwell with S0, when the head has not moved since.
    pub(super) dark_dwell: Option<usize>,
}

impl Reader<'_> {
    /// Grbl runs all of a block or nothing. gcode-sim's reader has its closed list of codes and
    /// its block checks, so the program goes through that reader first.
    pub(super) fn beam_refusals(&mut self, text: &str) {
        let Ok(grbl) = Dialect::by_name("grbl") else {
            return;
        };
        // Only the blocks are looked at: long chords keep the number of moves low.
        let options = Options {
            chord_mm: 1.0,
            ..Options::default()
        };
        for i in interpret(text, &grbl, &options).issues {
            if REFUSED.contains(&i.rule) {
                self.beam.refused.insert(i.line);
            } else if i.rule != ENDS_RUN {
                continue;
            }
            self.out.issues.push(i);
        }
    }

    pub(super) fn is_laser(&self) -> bool {
        self.t.process == Process::Laser
    }

    pub(super) fn beam_mode(&mut self, a: Act) {
        self.beam.mode = (a != Act::BeamOff).then_some(a);
    }

    /// The beam as it is in the move of the block, whose modes are read. `moves`: it has a move;
    /// `home`: that move is G28 or G30.
    pub(super) fn beam_before(&mut self, b: &Block, moves: bool, home: bool) {
        self.beam.power = self.word(b, 'S').or(self.beam.power);
        let s = self.beam.power.unwrap_or(0.0);
        let armed = self.beam.mode.is_some() && s > 0.0;
        let on = armed && matches!(self.motion, Some(10 | 20 | 30));
        let steady = self.beam.mode == Some(Act::BeamSteady);
        let mark = self.beam.through.is_some_and(|t| s < t);
        // A cut whose power falls under the user's limit ends there: the rest only marks.
        if self.lit && (!on || mark != self.values.mark) {
            self.off(b.line);
        }
        // No page says if G28 puts the beam out, so it counts as on (an error in `home`).
        if on && !self.lit && (steady || moves || home) {
            self.values = Values {
                mark,
                start: if steady { Start::Steady } else { Start::Moving },
                ..Values::default()
            };
            self.on(b.line);
            // Between the lines of an engraving such a dwell can be right.
            if let Some(line) = self.beam.dark_dwell.take().filter(|_| !mark) {
                let text = "a dwell with S0, and the cut starts in the same place: the beam is off in the dwell, so it pierces nothing";
                self.issue(line, Severity::Warning, "dwell-with-beam-off", text.into());
            }
        }
        if self.lit
            && let Some(v) = self.open_values()
        {
            let top = v.entry("power_s_max").or_insert(s);
            *top = top.max(s);
            let low = v.entry("power_s_min").or_insert(s);
            *low = low.min(s);
        }
        let Some(p) = self.word(b, 'P').filter(|_| b.has_code(('G', 40))) else {
            return;
        };
        if self.beam.mode.is_some() && self.beam.power == Some(0.0) && p > 0.0 {
            self.beam.dark_dwell = Some(b.line);
        }
        if self.lit && steady {
            if self.open.moved && p > 0.0 {
                let text = "a dwell with M3 in a cut: the beam burns on in one place";
                self.issue(b.line, Severity::Warning, "dwell-with-beam-on", text.into());
            } else if p > 0.0 {
                self.burns_in_place();
            }
            self.pierce_time("pierce_delay_s", p);
        } else if armed && p > 0.0 && !(self.lit && self.open.moved) {
            let text = if steady {
                "a dwell with M3 in the motion mode G0: the beam is off, so it pierces nothing (G1 must come before the dwell)"
            } else {
                "a dwell with M4: the beam is off while the head stands, so it pierces nothing (M3 burns in a dwell)"
            };
            self.issue(
                b.line,
                Severity::Warning,
                "dwell-with-beam-off",
                text.into(),
            );
        }
    }

    /// After the move: a stop or the end of the program.
    pub(super) fn beam_after(&mut self, b: &Block, done: bool) {
        if done {
            // M2 and M30 go back to the default modes, and M5 is one of them.
            self.beam.mode = None;
            if self.lit {
                self.off(b.line);
            }
        } else if self.lit
            && self.beam.mode == Some(Act::BeamSteady)
            && (b.has_code(('M', 0)) || b.has_code(('M', 10)))
        {
            self.burns_in_place();
            let text = "the program stops with M3 in force in a feed mode: the beam may burn on in one place";
            self.issue(b.line, Severity::Warning, "stop-with-beam-on", text.into());
        }
    }

    /// The text ends with no M2 or M30. A beam of M3 that still burns is the error of `end`.
    pub(super) fn beam_end(&mut self, line: usize) {
        let armed = self.beam.mode.is_some() && self.beam.power.is_some_and(|s| s > 0.0);
        if !armed || (self.lit && self.beam.mode == Some(Act::BeamSteady)) {
            return;
        }
        if self.lit {
            self.off(line);
        }
        let text = "the program ends with M3 or M4 in force and no M5, M2 or M30: the next feed move, also one by hand, turns the beam on";
        self.issue(line, Severity::Warning, "beam-armed-at-end", text.into());
    }

    /// A feed move with S0 under M3 or M4: the beam is off on purpose (between the lines of an
    /// engraving), so it is a move like G0 and not a cut that was forgotten.
    pub(super) fn beam_dark(&mut self, line: usize) -> bool {
        let dark = !self.lit && self.beam.mode.is_some() && self.beam.power == Some(0.0);
        if dark && !self.beam.told_dark {
            self.beam.told_dark = true;
            let text =
                "a feed move with S0: the beam is off and nothing is cut (the first of them)";
            self.issue(line, Severity::Note, "feed-with-s0", text.into());
        }
        dark
    }

    /// The values of the cut that is open.
    fn open_values(&mut self) -> Option<&mut std::collections::BTreeMap<&'static str, f64>> {
        match self.out.items.get_mut(self.open.at) {
            Some(Item::On { values, .. }) => Some(&mut values.set),
            _ => None,
        }
    }

    /// A feed in Z only with the beam on: the laser is on in G1, with M4 when the machine moves, so
    /// it burns in one place of the sheet. `known`: the height before it is, so Z does move.
    pub(super) fn beam_in_z(&mut self, line: usize, known: bool) {
        let text = match (self.open.moved, known) {
            (false, true) => return self.burns_in_place(),
            (true, true) => "a feed in Z only in a cut: the beam burns on in one place",
            (_, false) => {
                "a feed in Z only with the beam on, from a height that the program does not give: if Z moves, the beam burns in one place"
            }
        };
        self.issue(line, Severity::Warning, "z-feed-with-beam-on", text.into());
    }

    /// The beam stands before the first move of the open cut: a pierce.
    fn burns_in_place(&mut self) {
        if !self.open.moved
            && let Some(Item::On { values, .. }) = self.out.items.get_mut(self.open.at)
        {
            values.start = Start::InPlace;
        }
    }

    /// Adds a dwell before the first move of the open cut to its values.
    pub(super) fn pierce_time(&mut self, name: &'static str, p: f64) {
        if !self.open.moved
            && let Some(v) = self.open_values()
        {
            *v.entry(name).or_insert(0.0) += p;
        }
    }
}
