//! What F means in a tapping cycle on a Mazak in G94, as the user says it with the tap (`f=feed` or
//! `f=pitch`, #118). A parameter and H decide it on the machine, and neither is in the program.
//! And the pitch of a tapping cycle, on every control.
//! Provenance: the Mazak manual H740PB0041E p.208, p.216, p.220 and p.221 (ncfacts
//! `mazak-eia-iso`), in our own words; the field is our own.

use nc_lint::token::Block;

use crate::catalog::t;
use crate::dialect::Control;
use crate::interp::Interp;
use crate::threads::FeedMode;
use crate::tools::Shape;

/// The `f=` field of a tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapFeed {
    /// F is the feed in a minute.
    Feed,
    /// F is the pitch.
    Pitch,
}

impl TapFeed {
    /// Reads the field into `slot`; it is given once.
    pub(crate) fn set(slot: &mut Option<TapFeed>, v: &str) -> Result<(), String> {
        let read = match v {
            "feed" => TapFeed::Feed,
            "pitch" => TapFeed::Pitch,
            _ => return Err(t("tap_feed.takes_feed_or_pitch").into()),
        };
        match slot.replace(read) {
            None => Ok(()),
            Some(_) => Err(t("tap_feed.give_once").into()),
        }
    }

    /// Only a tap has the field.
    pub(crate) fn check(slot: Option<TapFeed>, shape: Shape) -> Result<(), String> {
        match (slot, shape) {
            (None, _) | (_, Shape::Tap(_)) => Ok(()),
            _ => Err(t("tap_feed.for_tap_only").into()),
        }
    }
}

impl Interp<'_> {
    /// The pitch (mm) that a block of a tapping cycle cuts: F over S in feed per minute (LinuxCNC p.972,
    /// Haas Mill Programming Workbook 2015 p.88 and p.89), F itself in feed per turn (FANUC America
    /// p.187), or on Centroid the thread lead Q of rigid tapping (CNC12 mill manual p.259). On Mazak
    /// F is a feed or the pitch, by H and a parameter (H740PB0041E p.208, p.216, p.220 and p.221), and
    /// a parameter sets G94 or G95 at power-on (p.34). Only after a G95 is F the pitch in each case;
    /// else the user says it ([`TapFeed`]).
    pub(crate) fn cycle_pitch(&mut self, b: &Block) -> Option<f64> {
        let scale = self.scale(b.line);
        let told = self.mazak_tap_feed(b);
        let lead = b.word('Q').and_then(|w| w.value);
        let pitch = if let (Control::Centroid, Some(q)) = (self.d.control, lead) {
            q * scale
        } else {
            let r = &self.st.rates;
            let (f, units) = r.feed?;
            let f = f * units.map_or(scale, |u| u.scale());
            match r.mode {
                FeedMode::PerTurn => f,
                FeedMode::PerMinute if self.d.control == Control::Mazak => match told? {
                    TapFeed::Pitch => f,
                    TapFeed::Feed if r.stated && !r.surface_speed => f / r.speed?,
                    TapFeed::Feed => return None,
                },
                FeedMode::PerMinute if !r.surface_speed => f / r.speed?,
                _ => return None,
            }
        };
        (pitch.is_finite() && pitch > 0.0).then_some(pitch)
    }

    /// Notes the H of each block of a tapping cycle, also of one that taps no hole: with L0 it stores
    /// the words of the cycle, for the holes of the blocks after it.
    pub(crate) fn note_tap_h(&mut self, b: &Block) {
        let taps = matches!(self.st.motion, Some(740 | 840));
        let own = b.codes('G').any(|c| matches!(c.1, 740 | 840));
        if self.d.control == Control::Mazak && taps && (own || b.has('H')) {
            self.mazak_tap_feed(b);
        }
    }

    /// What the user says of F for the tap in the spindle. H has a part in it too, so nothing is
    /// known from the block on whose H is not the one of the tap's first cycle. A block with no G74
    /// or G84 of its own keeps the H of its cycle.
    fn mazak_tap_feed(&mut self, b: &Block) -> Option<TapFeed> {
        let tool = self.st.tool?;
        let said = self.o.tools.get(&tool)?.tap_feed?;
        let h = b.word('H').and_then(|w| w.value);
        let own = b.codes('G').any(|c| matches!(c.1, 740 | 840));
        let taps = &mut self.st.rates.taps;
        if let Some((first, one)) = taps.get_mut(&tool) {
            *one &= !(own || h.is_some()) || *first == h;
        } else {
            taps.insert(tool, (h, true));
        }
        taps.get(&tool).is_some_and(|t| t.1).then_some(said)
    }
}
