//! The abrasive of a waterjet (#26): it flows only into an open water jet, and a cut without it
//! does not go through the sheet.
//! Provenance: general abrasive waterjet practice as CamCraft's own waterjet post states it (the
//! water first, then the abrasive; at the end the abrasive stops first); our own rules.

use gcode_sim::issue::Severity;
use nc_lint::token::Block;

use super::Reader;
use crate::codes::Act;

impl Reader<'_> {
    pub(super) fn abrasive(&mut self, line: usize, a: Act) {
        self.abrasive_on = a == Act::AbrasiveOn;
        if self.abrasive_on && !self.lit {
            let text = "the abrasive starts with the water off: it stands in the closed nozzle";
            self.issue(
                line,
                Severity::Warning,
                "abrasive-without-water",
                text.into(),
            );
        }
    }

    /// The water goes off.
    pub(super) fn water_off(&mut self, line: usize) {
        if self.abrasive_on {
            let text =
                "the water stops before the abrasive: the abrasive stands in the closed nozzle";
            self.issue(
                line,
                Severity::Warning,
                "abrasive-without-water",
                text.into(),
            );
        }
    }

    /// Before the move of the block. The standard's order in a block (p.41) has no user M code,
    /// so a valve beside a move or a dwell has no known place in it.
    ///
    /// The dwells before the first move of a cut are the valve's, then the pierce. Their P is as
    /// written: the standard has seconds (p.25), some controls take milliseconds.
    pub(super) fn jet_before(&mut self, b: &Block, moves: bool) {
        if self.t.stated.is_empty() {
            return;
        }
        let acts: Vec<Act> = b.codes('M').filter_map(|c| self.t.act(c)).collect();
        if moves && (acts.contains(&Act::AbrasiveOn) || acts.contains(&Act::AbrasiveOff)) {
            self.open.unsure = b.line;
            let text = "the abrasive starts or stops in a block with a move: which comes first is not known";
            self.error(b.line, "order-not-known", text);
        }
        if !b.has_code(('G', 40)) {
            return;
        }
        if !acts.is_empty() {
            let text = "a code of the water or the abrasive in a block with a dwell: which comes first is not known, so the dwell is not in the values of the cut";
            self.issue(b.line, Severity::Warning, "order-not-known", text.into());
            return;
        }
        if !self.lit {
            return;
        }
        let Some(p) = self.word(b, 'P') else { return };
        let cuts = self.abrasive_on || !self.t.has_abrasive();
        // With the abrasive off, a dwell at the end clears the nozzle.
        if self.open.moved && cuts && p > 0.0 {
            let text = "a dwell in a cut with the jet on: it cuts on in one place";
            self.issue(
                b.line,
                Severity::Warning,
                "dwell-with-water-on",
                text.into(),
            );
        }
        let name = if cuts {
            "pierce_dwell_p"
        } else {
            "valve_dwell_p"
        };
        self.pierce_time(name, p);
    }

    /// M0 or M1 with the water on. The stop is the last item of a block (p.41).
    pub(super) fn jet_stop(&mut self, b: &Block) {
        let stops = b.has_code(('M', 0)) || b.has_code(('M', 10));
        if self.lit && stops && !self.t.stated.is_empty() {
            let text = "the program stops with the water on: the jet cuts on in one place";
            self.issue(b.line, Severity::Warning, "stop-with-water-on", text.into());
        }
    }

    /// A cutting move: with no abrasive in the jet it is an error, once for each cut.
    pub(super) fn jet_move(&mut self, line: usize) {
        if !self.lit || self.abrasive_on || !self.t.has_abrasive() || self.open.told {
            return;
        }
        if self.open.unsure == line {
            return; // An error already: the order in the block is not known.
        }
        self.open.told = true;
        let text = "a cutting move with the abrasive off: the water alone may not go through the sheet (for a job with water only, leave --abrasive out)";
        self.error(line, "cut-with-no-abrasive", text);
    }
}
