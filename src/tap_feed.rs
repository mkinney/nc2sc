//! What F means in a tapping cycle on a Mazak in G94, as the user says it with the tap (`f=feed` or
//! `f=pitch`, #118). A parameter and H decide it on the machine, and neither is in the program.
//! Provenance: the Mazak manual H740PB0041E p.208, p.216, p.220 and p.221 (ncfacts
//! `mazak-eia-iso`), in our own words; the field is our own.

use nc_lint::token::Block;

use crate::catalog::t;
use crate::interp::Interp;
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
    /// What the user says of F for the tap in the spindle. H has a part in it too, so nothing is
    /// known from the block on whose H is not the one of the tap's first cycle. A block with no G74
    /// or G84 of its own keeps the H of its cycle.
    pub(crate) fn mazak_tap_feed(&mut self, b: &Block) -> Option<TapFeed> {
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
