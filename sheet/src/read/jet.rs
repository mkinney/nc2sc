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

    /// The dwells before the first move of a cut: the valve's, then the pierce. Their P is as
    /// written: the standard has seconds (p.25), some controls take milliseconds.
    pub(super) fn jet_dwell(&mut self, b: &Block) {
        if self.t.stated.is_empty() || !self.lit || !b.has_code(('G', 40)) {
            return;
        }
        let Some(p) = self.word(b, 'P') else { return };
        let cuts = self.abrasive_on || !self.t.has_abrasive();
        let name = if cuts {
            "pierce_dwell_p"
        } else {
            "valve_dwell_p"
        };
        self.pierce_time(name, p);
    }

    /// A cutting move: with no abrasive in the jet it is an error, once for each cut.
    pub(super) fn jet_move(&mut self, line: usize) {
        if !self.lit || self.abrasive_on || !self.t.has_abrasive() || self.open.told {
            return;
        }
        self.open.told = true;
        let text = "a cutting move with the abrasive off: the water alone may not go through the sheet (for a job with water only, leave --abrasive out)";
        self.error(line, "cut-with-no-abrasive", text);
    }
}
