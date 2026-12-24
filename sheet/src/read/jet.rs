//! The abrasive of a waterjet (#26): it flows only into an open water jet, and a cut without it
//! does not go through the sheet.
//! Provenance: general abrasive waterjet practice as CamCraft's own waterjet post states it (the
//! water first, then the abrasive; at the end the abrasive stops first); our own rules. G93, M6 and
//! the order in a block: NIST RS274NGC v3 (public), p.37, p.39 and p.41.

use gcode_sim::catalog::t;
use gcode_sim::issue::Severity;
use nc_lint::token::Block;

use super::Reader;
use crate::codes::{Act, Process};

#[derive(Debug, Default)]
pub(super) struct Nozzle {
    abrasive: bool,
    /// The warning for its height is given.
    told_low: bool,
    /// G93 is in force.
    pub(super) inverse_time: bool,
}

impl Reader<'_> {
    pub(super) fn is_waterjet(&self) -> bool {
        self.t.process == Process::Waterjet
    }

    /// The jet cuts through: with the abrasive off, it only clears the nozzle.
    fn jet_cuts(&self) -> bool {
        self.nozzle.abrasive || !self.t.has_abrasive()
    }

    /// The height of the nozzle with the water on. No code says where Z0 is, and some machines
    /// have it at the top of their travel, so this is a warning, once.
    pub(super) fn jet_height(&mut self, line: usize) {
        let low = self.is_waterjet() && self.lit && self.z.is_some_and(|z| z < 0.0);
        if low && !self.nozzle.told_low {
            self.nozzle.told_low = true;
            let text = t("sheet.read.jet.z_below_zero");
            self.issue(line, Severity::Warning, "head-in-sheet", text.into());
        }
    }

    /// A feed in Z only after the first move of a cut. `known`: the height before it is.
    pub(super) fn jet_in_z(&mut self, line: usize, known: bool) {
        if !self.open.moved || !self.jet_cuts() {
            return;
        }
        let text = if known {
            t("sheet.read.jet.z_feed_in_cut")
        } else {
            t("sheet.read.jet.z_feed_unknown")
        };
        self.issue(line, Severity::Warning, "z-feed-with-water-on", text.into());
    }

    pub(super) fn abrasive(&mut self, line: usize, a: Act) {
        self.nozzle.abrasive = a == Act::AbrasiveOn;
        if self.nozzle.abrasive && !self.lit {
            let text = t("sheet.read.jet.abrasive_no_water");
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
        if self.nozzle.abrasive {
            let text = t("sheet.read.jet.water_stops_first");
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
            let text = t("sheet.read.jet.abrasive_with_move");
            self.error(b.line, "order-not-known", text);
        }
        if !b.has_code(('G', 40)) {
            return;
        }
        if !acts.is_empty() {
            let text = t("sheet.read.jet.valve_with_dwell");
            self.issue(b.line, Severity::Warning, "order-not-known", text.into());
            return;
        }
        if !self.lit {
            return;
        }
        let Some(p) = self.word(b, 'P') else { return };
        let cuts = self.jet_cuts();
        // With the abrasive off, a dwell at the end clears the nozzle.
        if self.open.moved && cuts && p > 0.0 {
            let text = t("sheet.read.jet.dwell_in_cut");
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

    /// M0, M1 or M6 with the water on. The stop is the last item of a block (p.41); a tool change
    /// stops the program's path too, and the axes may move in it (p.39).
    pub(super) fn jet_stop(&mut self, b: &Block) {
        let text = if b.has_code(('M', 0)) || b.has_code(('M', 10)) {
            t("sheet.read.jet.stop_water_on")
        } else if b.has_code(('M', 60)) {
            t("sheet.read.jet.change_water_on")
        } else {
            return;
        };
        if self.lit && !self.t.stated.is_empty() {
            self.issue(b.line, Severity::Warning, "stop-with-water-on", text.into());
        }
    }

    /// A move in the motion `m`: in G93 a line with G1, G2 or G3 and no F is an error (p.37; for the
    /// plasma control Tormach UM10770 p.140). A laser has this from gcode-sim's reader.
    pub(super) fn jet_feed(&mut self, b: &Block, m: i64) {
        if !self.is_laser() && self.nozzle.inverse_time && m != 0 && !b.has('F') {
            self.error(b.line, "inverse-time", t("sheet.read.jet.g93_no_feed"));
        }
    }

    /// A cutting move: with no abrasive in the jet it is an error, once for each cut.
    pub(super) fn jet_move(&mut self, line: usize) {
        if !self.lit || self.nozzle.abrasive || !self.t.has_abrasive() || self.open.told {
            return;
        }
        if self.open.unsure == line {
            return; // An error already: the order in the block is not known.
        }
        self.open.told = true;
        let text = t("sheet.read.jet.move_no_abrasive");
        self.error(line, "cut-with-no-abrasive", text);
    }
}
