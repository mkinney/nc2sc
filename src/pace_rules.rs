//! Rules of single controls for the cycle time (#21): an F with no decimal point, and the way out of
//! a tapped hole. What a setting of the control decides is counted for a note, never silent.
//! Provenance: our own code; the control facts are ncfacts claims, cited where they are used.

use nc_lint::token::Block;

use crate::dialect::{self, Control};
use crate::interp::Interp;

/// Whether a setting of the control can read an F with no decimal point in a smaller unit than the
/// whole one taken here. `per_minute_mm`: the F is in mm a minute.
pub(crate) fn small_unit_feed(c: Control, per_minute_mm: bool) -> bool {
    match c {
        // Setting 77 (Haas 96-8210 p.518); parameter F91 bit 5 (Mazak H740PB0041E p.40); a
        // parameter (Okuma P200M p.29).
        Control::Haas | Control::Mazak | Control::Okuma => true,
        // Parameter 3401 bit 0 (B-64697EN/01 p.256), but the smallest unit of a feed in mm a minute
        // is 1 mm/min; a turn counts in 0.01 mm, and an inch in 0.01 inch/min (B-64694EN-2/01 p.80).
        Control::Fanuc => !per_minute_mm,
        _ => false,
    }
}

impl Interp<'_> {
    /// Keeps the J of a block of the cycle `g`, when it is a tapping cycle.
    pub(crate) fn keep_tap_out(&mut self, b: &Block, g: i64) {
        if dialect::tapping_codes(self.d.control).contains(&g)
            && let Some(j) = b.word('J')
        {
            self.st.cycle.tap_out = j.value;
        }
    }

    /// How many times faster than the way in the way out of a tapped hole is. On Haas J gives it
    /// (96-8210 p.405 and p.415); with no J, Setting 130 does, and it goes from 1 to 9 (Haas Mill
    /// Programming Workbook p.88 and p.89). On FANUC J is the spindle speed of the way out, which a
    /// parameter allows (B-64694EN-2/01 p.82 and p.89).
    pub(crate) fn tap_out(&mut self, b: &Block) -> f64 {
        let j = self.st.cycle.tap_out;
        let (times, settled) = match self.d.control {
            Control::Haas => {
                let read = j.filter(|j| (1.0..=9.0).contains(j));
                // No fact says that the J of an earlier block stays.
                (read.unwrap_or(1.0), read.is_some() && b.has('J'))
            }
            Control::Fanuc => (1.0, j.is_none()),
            _ => (1.0, true),
        };
        if !settled {
            self.out.clock.tap_out_open.at(b.line);
        }
        times
    }
}
