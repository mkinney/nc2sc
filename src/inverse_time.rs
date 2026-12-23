//! Inverse time feed (G93): each move that feeds has its own F, G53 with G1 too, and the controls
//! that run no canned cycle in it (#101, #110).
//! Provenance: ncfacts claims (data/ncfacts, page-checked; the pages are named below), in our own
//! words.

use nc_lint::token::Block;

use crate::dialect::Control;
use crate::interp::{Interp, fmt_code};
use crate::issue::Severity;

impl Interp<'_> {
    /// Checks a block that moves in the motion in force. Grbl and grblHAL have their own check of
    /// the whole block (`grbl_block.rs`, `grblhal_block.rs`), and Mach3 and Mach4 theirs.
    pub(crate) fn inverse_feed(&mut self, b: &Block) {
        if self.mach() {
            return self.mach_feed(b);
        }
        if self.d.is_grbl_family() || !self.st.rates.inverse_time() {
            return;
        }
        let name = self.d.name;
        let (cycle, m) = match self.st.motion {
            Some(m @ (10 | 20 | 30)) => (false, m),
            Some(m @ (730 | 740 | 760 | 810..=890)) => (true, m),
            _ => return,
        };
        if cycle && self.d.linuxcnc_family() {
            // LinuxCNC p.963, PathPilot KB 1100MX p.16.
            let text = format!(
                "G{} in G93: {name} runs no canned cycle in inverse time",
                fmt_code(m)
            );
            self.issue(b.line, Severity::Error, "inverse-time", text);
            return;
        }
        if b.has('F') {
            return;
        }
        let page = match self.d.control {
            Control::LinuxCnc => "p.975",
            Control::Tormach => "KB 1100MX p.15",
            Control::Haas => "96-8210 p.420",
            _ => {
                let text = format!(
                    "a feed move without F in G93: no fact says if {name} keeps the last F, so the feed is not known; write F in each one"
                );
                self.once(b.line, Severity::Warning, "inverse-time", text);
                return;
            }
        };
        let text = format!("a feed move without F in G93: {name} needs it in each one ({page})");
        self.issue(b.line, Severity::Error, "inverse-time", text);
    }

    /// The same for G53 with G1, which feeds. On Centroid G53 is a rapid (CNC12 mill manual p.252).
    pub(crate) fn inverse_g53(&mut self, b: &Block, g: i64) {
        if g == 530 && self.st.motion == Some(10) && self.d.control != Control::Centroid {
            self.inverse_feed(b);
        }
    }
}
