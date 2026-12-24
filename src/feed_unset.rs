//! A feed move with no feed (#114): no F so far, an F that is not above 0, or no F since the feed
//! mode changed. In G93 a missing F is reported by `inverse_time.rs`, and Grbl and grblHAL refuse the
//! block (`grbl_block.rs`, `grblhal_block.rs`). A tapping feed has its pitch: `thread_check.rs`.
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use crate::catalog::{t, tr};
use crate::dialect::Control;
use crate::interp::Interp;
use crate::issue::Severity;
use crate::pace::{FeedWords, Mode};

/// Why a feed move has no feed.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lack {
    /// The program has given no F.
    Never,
    /// F0, or a negative one.
    Zero,
    /// None since G93, G94 or G95 changed the feed mode.
    Changed,
}

impl FeedWords {
    fn lack(&self) -> Option<Lack> {
        match self.feed {
            _ if self.turn.is_some() => None,
            Some((f, _)) if f > 0.0 => None,
            Some(_) => Some(Lack::Zero),
            None if self.mode == Mode::Inverse => None,
            None if self.changed => Some(Lack::Changed),
            None => Some(Lack::Never),
        }
    }
}

/// The page that makes it an error. Haas has no feed at power-on and keeps one from before the
/// program (Mill Programming Workbook 2015 p.24), so there, and where no fact says what the control
/// does, it is a warning. The LinuxCNC and PathPilot pages are of G1 to G3, not of a cycle.
fn page(control: Control, lack: Lack, cycle: bool) -> Option<&'static str> {
    match (control, lack) {
        (Control::Fanuc, Lack::Never | Lack::Zero) => Some("FANUC B-64697EN/01 p.410, PS0011"),
        (Control::LinuxCnc, Lack::Changed) if !cycle => Some("p.975"),
        (Control::LinuxCnc, _) if !cycle => Some("p.932, p.933"),
        (Control::Tormach, Lack::Changed) if !cycle => Some("KB 1100MX p.15"),
        (Control::Tormach, _) if !cycle => Some("KB 1100MX p.5"),
        _ => None,
    }
}

impl Interp<'_> {
    /// Reports the feed move that comes next when it has no feed: once for each reason.
    pub(crate) fn feed_lack(&mut self, line: usize, cycle: bool) {
        if self.d.is_grbl_family() {
            return;
        }
        let Some(lack) = self.st.rates.words.lack() else {
            return;
        };
        let why = t(match lack {
            Lack::Never => "feed_unset.none_given",
            Lack::Zero => "feed_unset.not_above_zero",
            Lack::Changed => "feed_unset.mode_changed",
        });
        let name = self.d.name;
        match page(self.d.control, lack, cycle) {
            Some(page) => {
                let text = tr!("feed_unset.error", why = why, name = name, page = page);
                self.once(line, Severity::Error, "feed-unset", text);
            }
            None => {
                let text = tr!("feed_unset.not_known", why = why, name = name);
                self.once(line, Severity::Warning, "feed-unset", text);
            }
        }
    }
}
